//! The kind of a whole code that is no secret (`main`'s `scan_read::public_kind`, `text_kind`
//! and `unknown_kind`), from what Files files it as and its text.

use faraday_bip::silent::{address_of, decode_address};
use faraday_codec::bip21;
use faraday_crypto::work::Compute;
use faraday_kernel::ScanFor;
use faraday_kernel::session::FileKind;
use faraday_port::Text;

use crate::files::lines_hold_secret;
use crate::{Fed, Kind, State, Whole, secret_text_kind};

/// Costs, for base43 text, a base43 decoding of up to 8,192 characters (a Krux encrypted code's
/// check). The kind of a whole code that is no secret, from what Files files it as (`kind`) and
/// its text: an address and a payment request are told apart here, since nothing files them.
pub fn public_kind(kind: FileKind, enveloped: bool, data: &[u8]) -> Kind {
    // Valid text is borrowed; only bytes that are not text are copied, and that copy is wiped.
    let lossy;
    let text = match core::str::from_utf8(data) {
        Ok(t) => t,
        Err(_) => {
            lossy = Text::from_utf8_lossy(data);
            lossy.as_str()
        }
    };
    if enveloped {
        return Kind::File;
    }
    match kind {
        FileKind::Psbt => Kind::Psbt,
        FileKind::Wallet | FileKind::SecretWallet => Kind::Wallet,
        FileKind::Transaction => Kind::Transaction,
        FileKind::Message => Kind::Message,
        FileKind::Key | FileKind::KeyWithSecret => Kind::AccountKey,
        FileKind::KruxCode => Kind::Kef,
        FileKind::Words => Kind::SeedWords,
        FileKind::Share => Kind::SplitSheets,
        FileKind::Entries => Kind::Entries,
        FileKind::SeedPart => Kind::Codex32Share,
        FileKind::Gpg => Kind::Gpg,
        FileKind::Sheet
        | FileKind::Vault
        | FileKind::EfiImage
        | FileKind::Kdbx
        | FileKind::KdbxOther
        | FileKind::CoreWallet
        | FileKind::Pdf => Kind::File,
        FileKind::Text | FileKind::KeyLine | FileKind::Other => {
            match text_kind(text, kind != FileKind::Other) {
                Kind::Text | Kind::Unreadable if faraday_codec::kef::recognize(data).is_some() => {
                    Kind::Kef
                }
                other => other,
            }
        }
    }
}

/// Text that names nothing, or bytes that are none of the kinds: what a code is once it is said
/// not to be encrypted.
pub fn unknown_kind(data: &[u8]) -> Kind {
    let printable = core::str::from_utf8(data).is_ok();
    text_kind(&Text::from_utf8_lossy(data), printable)
}

/// A lookup. What text Files keeps as a note, or reads as nothing, is: an address, a payment
/// request, labels, an invoice, a web address, or text.
fn text_kind(text: &str, printable: bool) -> Kind {
    let t = text.trim();
    let lower = Text::ascii_lowercase(t);
    if lower.starts_with("bitcoin:") {
        return Kind::PaymentRequest;
    }
    if (lower.starts_with("sp1") || lower.starts_with("tsp1")) && !t.contains(char::is_whitespace) {
        return Kind::SilentAddress;
    }
    // An address's characters, as many as one has: the owner checks it against the loaded wallets
    // before it is named.
    let address = t.len() >= 26
        && !t.contains(char::is_whitespace)
        && faraday_bip::keys::Network::ALL
            .iter()
            .any(|&n| faraday_bip::address::is_address_prefix(t, n));
    if address {
        return Kind::Address;
    }
    if lower.starts_with("lightning:")
        || lower.starts_with("lnbc")
        || lower.starts_with("lntb")
        || lower.starts_with("lno1")
        || lower.starts_with("lnr1")
    {
        return Kind::Invoice;
    }
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Kind::Web;
    }
    let labels = t.lines().filter(|l| !l.trim().is_empty()).all(|l| {
        let l = l.trim();
        l.starts_with('{') && l.contains("\"type\"") && l.contains("\"ref\"")
    });
    if !t.is_empty() && labels {
        return Kind::Labels;
    }
    if printable {
        Kind::Text
    } else {
        Kind::Unreadable
    }
}

/// Costs a `classify` of the code's bytes, and for base43 text what [`public_kind`] costs.
/// Whether one code's bytes are a code Faraday shows as public, read as the scanner reads it: a
/// wallet's descriptor, an account key, an address or a silent payments address, a payment
/// request, a Lightning node's id (a compressed public key in hex) or a Krux encrypted code.
/// Anything else, text the scanner cannot name included, is none: an address is one whose checksum
/// holds, and a payment request a link to one that says nothing else that reads as a secret.
pub fn public_code(c: &Compute, data: &[u8]) -> bool {
    if faraday_codec::kef::recognize(data).is_some() {
        return true;
    }
    let kind = crate::classify(c, "", data);
    let text = core::str::from_utf8(data).ok();
    match public_kind(kind, false, data) {
        Kind::Wallet => kind == FileKind::Wallet,
        Kind::AccountKey => kind == FileKind::Key,
        Kind::Address | Kind::SilentAddress => {
            kind == FileKind::Text && text.is_some_and(faraday_bip::address::parses)
        }
        Kind::PaymentRequest => {
            kind == FileKind::Text && text.is_some_and(|t| payment_request(c, t))
        }
        Kind::Text => text.is_some_and(node_id),
        _ => false,
    }
}

/// Costs a `lines_hold_secret` over what the link says beside its address. Whether `text` is a
/// `bitcoin:` link to an address whose checksum holds (on chain, or the silent payments address in
/// `sp`) and nothing it says beside it, its label and message among them, reads as a secret.
fn payment_request(c: &Compute, text: &str) -> bool {
    let t = text.trim();
    let Ok(uri) = bip21::parse(t) else {
        return false;
    };
    let pays = if uri.address.is_empty() {
        address_of(t).is_some_and(|a| decode_address(a).is_ok())
    } else {
        faraday_bip::address::parses(uri.address)
    };
    pays && bip21::texts(t).is_ok_and(|said| {
        let lines: Vec<&str> = said.iter().flat_map(|s| s.lines()).collect();
        !lines_hold_secret(c, &lines)
            && lines
                .iter()
                .all(|l| crate::line_form(c, l).is_none() && secret_text_kind(c, l).is_none())
    })
}

/// Costs what [`State::feed`] and [`public_code`] cost for each code. What a picture's codes are as
/// files, each read in turn in a scan for a file, a transfer in parts put together (`main`'s
/// `read_code` and `picture_holds`). `None` when any of them is a seed's (a CompactSeedQR's text
/// that reads as something else too among them), is a secret the scan refuses, is no code a file
/// is made of, or is a part of a transfer the others do not complete. An address and a payment
/// request to one are no file and are passed over, as on `main`.
pub fn picture_files(c: &Compute, codes: &[Vec<u8>]) -> Option<Vec<Whole>> {
    let mut scan = State::new();
    let mut files = Vec::new();
    for code in codes {
        if faraday_intake::seedqr_words(code).is_some() {
            return None;
        }
        if on_chain(code) && public_code(c, code) {
            continue;
        }
        match scan.feed(c, ScanFor::File, code) {
            Fed::Whole(whole) if !whole.kind().secret() => files.push(whole),
            Fed::Waiting => {}
            Fed::Whole(_) | Fed::Refused(_) => return None,
        }
    }
    (!scan.in_parts()).then_some(files)
}

/// Whether a code is an on-chain address, or a `bitcoin:` link to one: what `main`'s
/// `address_read` takes, so that nothing is filed.
fn on_chain(code: &[u8]) -> bool {
    core::str::from_utf8(code).is_ok_and(|text| {
        let t = text.trim();
        let address = bip21::parse(t).map_or(t, |uri| uri.address);
        faraday_bip::address::parses(address) && decode_address(address).is_err()
    })
}

/// Whether `text` is a Lightning node's id: a compressed secp256k1 public key, 66 hex digits.
fn node_id(text: &str) -> bool {
    let t = text.trim();
    t.len() == 66
        && t.parse::<faraday_bip::bitcoin::secp256k1::PublicKey>()
            .is_ok()
}
