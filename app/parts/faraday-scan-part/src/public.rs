//! The kind of a whole code that is no secret (`main`'s `scan_read::public_kind`, `text_kind`
//! and `unknown_kind`), from what Files files it as and its text.

use faraday_bip::bitcoin::bip32::Xpub;
use faraday_bip::origin::KeyOrigin;
use faraday_crypto::work::Compute;
use faraday_kernel::ScanFor;
use faraday_kernel::session::FileKind;
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use crate::files::lines_hold_secret;
use crate::parts::{UrFed, ur_feed, ur_kept};
use crate::{Fed, Kind, State, Whole, secret_text_kind};

/// Costs, for base43 text, a base43 decoding of up to 8,192 characters. The envelope of a Krux
/// encrypted code, in any form it is carried in; none for bytes that are no such code.
pub(crate) fn krux(code: &[u8]) -> Option<faraday_codec::kef::Envelope> {
    faraday_codec::kef::recognize(code).map(|found| found.envelope)
}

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
                Kind::Text | Kind::Unreadable if krux(data).is_some() => Kind::Kef,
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
        && faraday_bip::keys::Network::ALL.iter().any(|&n| {
            // A code holds a SegWit address in capitals often (BIP-173), and never in both.
            faraday_bip::address::is_address_prefix(t, n)
                || (!t.bytes().any(|b| b.is_ascii_lowercase())
                    && faraday_bip::address::is_bech32_prefix(&lower, n))
        });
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
/// wallet's descriptor, a split sheet of one, an account key (its text, or its `ur:crypto-account`
/// code), an address or a silent payments address, a payment request, a Lightning node's id (a
/// compressed public key in hex), an armoured PGP public key or signature, or a Krux encrypted code.
/// Anything else, text the scanner cannot name included, is none: an address is one whose checksum
/// holds, and a payment request a link to one that says nothing else that reads as a secret.
pub fn public_code(c: &Compute, data: &[u8]) -> bool {
    if ur_account_key(c, data) || krux(data).is_some() {
        return true;
    }
    let kind = crate::classify(c, "", data);
    let text = core::str::from_utf8(data).ok();
    match public_kind(kind, false, data) {
        Kind::Wallet => kind == FileKind::Wallet,
        Kind::AccountKey => kind == FileKind::Key,
        // A whole block of public packets with no secret in its text, as the same `.asc` file is.
        Kind::Gpg => kind == FileKind::Gpg,
        // A split sheet: a wallet's description with keys left off, never a seed's share
        // (`FileKind::SeedPart`).
        Kind::SplitSheets => kind == FileKind::Share,
        Kind::Address | Kind::SilentAddress | Kind::PaymentRequest => {
            kind == FileKind::Text && text.is_some_and(|t| pays_on_chain(c, t).is_some())
        }
        Kind::Text => text.is_some_and(node_id),
        _ => false,
    }
}

/// Costs a `classify` of what the code reads as. Whether `data` is a whole `ur:crypto-account` code
/// of one account key: read as the scanner reads it, and the same code again when that key is
/// written. A seed, a private key, a wallet, a part of a code and a type the scanner does not read
/// are none, and neither is a code with a member the reader passes over, such as a name: what that
/// member says would leave unread.
fn ur_account_key(c: &Compute, data: &[u8]) -> bool {
    let mut decoder = faraday_codec::ur::Decoder::new();
    let Ok(text) = core::str::from_utf8(data) else {
        return false;
    };
    let Ok(UrFed::Whole { message, .. }) = ur_feed(&mut decoder, text) else {
        return false;
    };
    let faraday_codec::ur::Message::Other { cbor, .. } = &message else {
        return false;
    };
    let cbor = cbor.clone();
    let Ok((_, _, read)) = ur_kept(message, true) else {
        return false;
    };
    if crate::classify(c, "", &read) != FileKind::Key {
        return false;
    }
    let Some((origin, xpub)) = core::str::from_utf8(&read)
        .ok()
        .and_then(crate::read_key)
        .as_deref()
        .and_then(origin_and_xpub)
    else {
        return false;
    };
    let path = origin.key_path();
    let fp = *origin.fingerprint.as_bytes();
    [false, true].iter().any(|&wpkh| {
        faraday_qr::registry::account_cbor(fp, path.steps(), &xpub, wpkh)[..] == cbor[..]
    })
}

/// The two parts of a key written `[fingerprint/path]xpub`.
fn origin_and_xpub(key: &str) -> Option<(KeyOrigin, Xpub)> {
    let (origin, xpub) = key.strip_prefix('[')?.split_once(']')?;
    Some((KeyOrigin::parse_inner(origin).ok()?, xpub.parse().ok()?))
}

/// Costs a `lines_hold_secret` over what a link says beside its address. What `text` pays to, where
/// it is an address whose checksum holds or a `bitcoin:` link to one and nothing the link says
/// beside it, its label and message among them, reads as a secret: whether that is an address on
/// chain, else a silent payments address. `None` for any other text.
fn pays_on_chain(c: &Compute, text: &str) -> Option<bool> {
    let pays = faraday_intake::pays_to(text)?;
    let lines: Vec<&str> = pays.said.iter().flat_map(|s| s.lines()).collect();
    let clean = !lines_hold_secret(c, &lines)
        && lines
            .iter()
            .all(|l| crate::line_form(c, l).is_none() && secret_text_kind(c, l).is_none());
    clean.then_some(pays.on_chain)
}

/// Costs what [`State::feed`] and [`public_code`] cost for each code. What a picture's codes are as
/// files, each read in turn in a scan for a file, a transfer in parts put together (`main`'s
/// `read_code` and `picture_holds`). `None` when any of them is a seed's (a CompactSeedQR's text
/// that reads as something else too among them), is a secret the scan refuses, is no code a file
/// is made of, or is a part of a transfer the others do not complete. An on-chain address and a
/// payment request to one are no file and are passed over, as on `main`.
pub fn picture_files(c: &Compute, codes: &[Vec<u8>]) -> Option<Vec<Whole>> {
    let mut scan = State::new();
    let mut files = Vec::new();
    for code in codes {
        if faraday_intake::seedqr_words(code).is_some() {
            return None;
        }
        // What `main`'s `address_read` takes, and files nothing of.
        if core::str::from_utf8(code).is_ok_and(|t| pays_on_chain(c, t) == Some(true)) {
            continue;
        }
        match scan.feed(c, ScanFor::File, code) {
            Fed::Whole(whole) if !whole.kind().secret() => files.push(whole),
            Fed::Waiting => {}
            Fed::Whole(_) | Fed::Refused(_) => return None,
        }
    }
    (!scan.in_parts() && !scan.replaced).then_some(files)
}

/// Whether `text` is a Lightning node's id: a compressed secp256k1 public key, 66 hex digits.
fn node_id(text: &str) -> bool {
    let t = text.trim();
    t.len() == 66
        && t.parse::<faraday_bip::bitcoin::secp256k1::PublicKey>()
            .is_ok()
}

/// What a Krux code held, as a file for Files.
pub struct OpenedFile {
    /// The name it was sent under, in Faraday's file envelope.
    pub named: Option<Text>,
    /// The extension of a file with no name.
    pub ext: &'static str,
    /// Its bytes: public, except those of a file sent as one, which Files marks as it finds them.
    pub data: Bytes,
}

/// Costs what one read of a scan for a key costs, a `classify`, and for text a check of each line.
/// What the contents of a Krux code opened are as a file, where they are a public kind Files knows,
/// text that names something (an invoice, a silent payments address, labels, a web address) or a
/// file sent as one in Faraday's envelope (`main`'s `file_scanned` and `scanned_secret`). None for
/// a secret, a key or a wallet file beside secret text `classify` knows included, for text that
/// names nothing and for a code still sealed. `classify` does not know every secret: the caller
/// asks `faraday_secrets::check` first. An address on chain is no file either ([`on_chain`]).
pub fn opened_file(c: &Compute, code: &[u8]) -> Option<OpenedFile> {
    let Fed::Whole(whole) = State::new().feed(c, ScanFor::Key, code) else {
        return None;
    };
    let kind = whole.kind();
    if kind.secret() || on_chain(kind, code) {
        return None;
    }
    let (named, ext, mut data) = whole.into_parts();
    let text = matches!(
        kind,
        Kind::Invoice | Kind::SilentAddress | Kind::PaymentRequest | Kind::Labels | Kind::Web
    ) && core::str::from_utf8(&data)
        .is_ok_and(|t| !lines_hold_secret(c, &t.lines().collect::<Vec<_>>()));
    let known = match crate::classify(c, "", &data) {
        FileKind::Text => text,
        FileKind::Psbt
        | FileKind::Wallet
        | FileKind::Transaction
        | FileKind::Message
        | FileKind::Key
        | FileKind::Share
        | FileKind::Gpg
        | FileKind::Sheet
        | FileKind::Vault
        | FileKind::EfiImage
        | FileKind::Kdbx
        | FileKind::KdbxOther
        | FileKind::CoreWallet
        | FileKind::Pdf => true,
        _ => false,
    };
    (known || named.is_some()).then(|| OpenedFile {
        named,
        ext,
        data: Bytes::new(core::mem::take(&mut *data)),
    })
}

/// A lookup. Whether a code read as `kind` is an address on chain, or a payment request to one:
/// what `main`'s `address_read` took to the address check, and filed nothing of.
pub fn on_chain(kind: Kind, code: &[u8]) -> bool {
    match kind {
        Kind::Address => true,
        Kind::PaymentRequest => core::str::from_utf8(code)
            .ok()
            .and_then(faraday_intake::pays_to)
            .is_some_and(|pays| pays.on_chain),
        _ => false,
    }
}
