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
    WrongNetwork { of: Network, here: Network },
}

/// What a pasted secret is, as the refusal words it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Secret {
    Words,
    PrivateKey,
    SeedQr,
    Share,
}

/// Costs what `secret_text` costs (a mnemonic's checksum, a WIF's checksum) and a codex32 and
/// SLIP-39 parse. Why pasted text is refused for holding a secret.
pub fn pasted_secret(c: &Compute, text: &str) -> Option<Secret> {
    let t = text.trim();
    let words: Vec<&str> = t.split_whitespace().collect();
    if matches!(words.len(), 12 | 15 | 18 | 21 | 24)
        && faraday_bip::bip39::Language::ALL
            .iter()
            .any(|l| words.iter().all(|w| l.find_in(w).is_some()))
    {
        return Some(Secret::Words);
    }
    match faraday_intake::secret_text(c, t) {
        Some(faraday_intake::TextSecret::Words) => return Some(Secret::Words),
        Some(_) => return Some(Secret::PrivateKey),
        None => {}
    }
    if faraday_keys::identity::is_wif(t) {
        return Some(Secret::PrivateKey);
    }
    if matches!(t.len(), 48 | 96) && t.bytes().all(|b| b.is_ascii_digit()) {
        return Some(Secret::SeedQr);
    }
    let lower = faraday_text::Text::lowercase(t);
    if faraday_bip::codex32::Codex32::parse(&lower).is_ok()
        || faraday_bip::slip39::Share::parse(&lower).is_ok()
    {
        return Some(Secret::Share);
    }
    None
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
}
