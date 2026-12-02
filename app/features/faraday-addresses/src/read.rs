//! What typed, pasted or scanned text is as an address (`main`'s `Faraday::address_read`), and
//! the secret check a pasted text goes through first (`main`'s `scan_key::pasted_secret`).

use faraday_bip::bitcoin::Address;
use faraday_bip::bitcoin::address::NetworkUnchecked;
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
        K::SeedWords => Secret::Words,
        K::SeedQr | K::CompactSeedQr => Secret::SeedQr,
        K::Codex32Secret | K::Codex32Share | K::Slip39Share => Secret::Share,
        _ => Secret::PrivateKey,
    })
}

/// `None` when `text` is not an address; the refusal; or the address, from a `bitcoin:` link as
/// well.
pub fn address_read(text: &str, net: Network) -> Option<Result<Address, Unread>> {
    let t = text.trim();
    let mut is_uri = false;
    let t = match faraday_codec::bip21::parse(t) {
        Ok(uri) => {
            is_uri = true;
            uri.address
        }
        Err(faraday_codec::bip21::Error::NotUri) => t,
        Err(faraday_codec::bip21::Error::Required) => return Some(Err(Unread::UriRequired)),
        Err(faraday_codec::bip21::Error::Malformed) => return Some(Err(Unread::UriMalformed)),
    };
    let Ok(addr) = t.parse::<Address<NetworkUnchecked>>() else {
        let whole = t.len() >= 26
            && t.bytes().all(|b| b.is_ascii_alphanumeric())
            && Network::ALL
                .iter()
                .any(|&n| faraday_bip::address::is_address_prefix(t, n));
        if whole {
            return Some(Err(Unread::ChecksumFails));
        }
        return (is_uri && !t.is_empty()).then_some(Err(Unread::UriMalformed));
    };
    if addr.is_valid_for_network(net.into()) {
        return Some(Ok(addr.assume_checked()));
    }
    let of = Network::ALL
        .iter()
        .copied()
        .find(|&n| addr.is_valid_for_network(n.into()))
        .unwrap_or(net);
    Some(Err(Unread::WrongNetwork { of, here: net }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDR: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";

    /// Invariant: an address of another network is refused naming both networks; a `bitcoin:` link gives its address; a checksum fault is told apart from text that is no address.
    /// Regression: a wrong-network address checked as if it were the loaded network's.
    /// Owner: app
    #[test]
    fn address_text_is_read_as_main_read_it() {
        let main = Network::Mainnet;
        assert!(matches!(address_read(ADDR, main), Some(Ok(_))));
        let uri = format!("bitcoin:{ADDR}");
        assert!(matches!(address_read(&uri, main), Some(Ok(_))));
        assert!(matches!(
            address_read(ADDR, Network::Testnet),
            Some(Err(Unread::WrongNetwork {
                of: Network::Mainnet,
                here: Network::Testnet
            }))
        ));
        let bad = format!("{}x", &ADDR[..ADDR.len() - 1]);
        assert_eq!(
            address_read(&bad, main).and_then(Result::err),
            Some(Unread::ChecksumFails)
        );
        assert!(address_read("hello", main).is_none());
    }

    /// Invariant: Text of a seed's words or a private key is named as the secret it is, and an address is none.
    /// Regression: The secret check answered nothing for a seed's words, so a pasted seed was read as an address.
    /// Owner: app
    #[test]
    fn pasted_secrets_are_named() {
        let c = faraday_app_test::test_compute();
        let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        assert_eq!(pasted_secret(c, words), Some(Secret::Words));
        let wif = "5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ";
        assert_eq!(pasted_secret(c, wif), Some(Secret::PrivateKey));
        assert_eq!(pasted_secret(c, ADDR), None);
    }
}
