//! What typed, pasted or scanned text is as an address (`main`'s `Faraday::address_read`), and
//! the secret check a pasted text goes through first (`main`'s `scan_key::pasted_secret`).

use faraday_bip::bitcoin::Address;
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_kernel::Public;

/// Why text that is address-like is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Unread {
    /// A payment link that needs something this device does not read.
    UriRequired,
    /// A payment link that is not well formed.
    UriMalformed,
    /// An address's characters that fail its checksum.
    ChecksumFails,
    /// An address of another network: the network it is for and the one in use.
    WrongNetwork {
        /// The network the address is for.
        of: Network,
        /// The network in use.
        here: Network,
    },
}

/// What a pasted secret is, as the refusal words it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Secret {
    /// Mnemonic words.
    Words,
    /// A wallet-import-format private key was pasted.
    PrivateKey,
    /// A SeedQR, the digits that encode a seed's words, was pasted.
    SeedQr,
    /// A codex32 share.
    Share,
}

/// Costs what `faraday_secrets::check` costs. Why pasted text is refused for holding a secret:
/// the shared text check's (`faraday-secrets`), one check for every field that refuses a
/// secret. A text too long for the check is not a secret here: the field takes at most
/// [`crate::FIELD_MAX`] characters and a file is read for addresses whole.
pub fn pasted_secret(c: &Compute, text: &str) -> Option<Secret> {
    use faraday_secrets::{SecretKind as K, TextCheck};
    let kind = match faraday_secrets::check(c, text) {
        TextCheck::Fine | TextCheck::TooLong => return None,
        TextCheck::Secret(k) | TextCheck::Inside(k) => k,
        TextCheck::Partial => return Some(Secret::Share),
        TextCheck::SeedHex => return Some(Secret::Words),
    };
    Some(match kind {
        // Words that fail their checksum, a node's words and a seed in a UR code are a seed too.
        K::SeedWords | K::BadChecksum | K::Aezeed | K::UrSeed => Secret::Words,
        K::SeedQr | K::CompactSeedQr => Secret::SeedQr,
        K::Codex32Secret | K::Codex32Share | K::Slip39Share => Secret::Share,
        _ => Secret::PrivateKey,
    })
}

/// Costs what `faraday_intake::address::read` costs. `None` when `text` is not an address; the
/// refusal; or the address, from a `bitcoin:` link as well: the intake's reading, in this
/// feature's refusal.
pub fn address_read(text: &str, net: Network) -> Option<Result<Address, Unread>> {
    use faraday_intake::address::Refusal as R;
    Some(
        faraday_intake::address::read(text, net)?.map_err(|r| match r {
            R::UriRequired => Unread::UriRequired,
            R::UriMalformed => Unread::UriMalformed,
            R::ChecksumFails => Unread::ChecksumFails,
            R::WrongNetwork { of, here } => Unread::WrongNetwork { of, here },
        }),
    )
}
