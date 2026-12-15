//! The kind of a whole code that is no secret (`main`'s `scan_read::public_kind`, `text_kind`
//! and `unknown_kind`), from what Files files it as and its text.

use faraday_kernel::session::FileKind;
use faraday_port::Text;

use crate::Kind;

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
/// Anything else, text the scanner cannot name included, is none.
pub fn public_code(c: &faraday_crypto::work::Compute, data: &[u8]) -> bool {
    public(c, data).is_some()
}

/// Costs what [`public_code`] costs. Whether a lock keeps a picture that holds this code
/// (`main`'s `may_be_secret` of what a picture's codes hold): a public code that could be no
/// seed's, a CompactSeedQR's text that reads as something else too among them, and is not a Krux
/// encrypted one, which may hold a key.
pub fn kept_code(c: &faraday_crypto::work::Compute, data: &[u8]) -> bool {
    public(c, data) == Some(Public::Plain) && faraday_intake::seedqr_words(data).is_none()
}

/// How a public code is public.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Public {
    /// A Krux encrypted code.
    Sealed,
    /// One that holds nothing secret.
    Plain,
}

/// What [`public_code`] says of a code, and how.
fn public(c: &faraday_crypto::work::Compute, data: &[u8]) -> Option<Public> {
    if faraday_codec::kef::recognize(data).is_some() {
        return Some(Public::Sealed);
    }
    let kind = crate::classify(c, "", data);
    match public_kind(kind, false, data) {
        Kind::Wallet => kind == FileKind::Wallet,
        Kind::AccountKey => kind == FileKind::Key,
        Kind::Address | Kind::SilentAddress | Kind::PaymentRequest => true,
        Kind::Text => core::str::from_utf8(data).is_ok_and(node_id),
        _ => false,
    }
    .then_some(Public::Plain)
}

/// Whether `text` is a Lightning node's id: a compressed secp256k1 public key, 66 hex digits.
fn node_id(text: &str) -> bool {
    let t = text.trim();
    t.len() == 66
        && t.parse::<faraday_bip::bitcoin::secp256k1::PublicKey>()
            .is_ok()
}
