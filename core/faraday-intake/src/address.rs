//! What typed, pasted, scanned or filed text is as a Bitcoin address: an
//! address alone or in a `bitcoin:` link (BIP 21), and the addresses a
//! file holds. Nothing here is a secret.

use faraday_bip::bitcoin::Address;
use faraday_bip::bitcoin::address::NetworkUnchecked;
use faraday_bip::keys::Network;

pub use faraday_codec::address_text::Found;

/// Why text that is address-like is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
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

/// Costs a BIP 21 read and an address parse. `None` when `text` is not an
/// address; the refusal; or the address on `net`, from a `bitcoin:` link
/// as well.
pub fn read(text: &str, net: Network) -> Option<Result<Address, Refusal>> {
    let t = text.trim();
    let mut is_uri = false;
    let t = match faraday_codec::bip21::parse(t) {
        Ok(uri) => {
            is_uri = true;
            uri.address
        }
        Err(faraday_codec::bip21::Error::NotUri) => t,
        Err(faraday_codec::bip21::Error::Required) => return Some(Err(Refusal::UriRequired)),
        Err(faraday_codec::bip21::Error::Malformed) => return Some(Err(Refusal::UriMalformed)),
    };
    let Ok(addr) = t.parse::<Address<NetworkUnchecked>>() else {
        // A bech32 address may be written in capitals (BIP 173), as a QR code holds it; one in
        // both cases is no address.
        let capitals = !t.bytes().any(|b| b.is_ascii_lowercase());
        let whole = t.len() >= 26
            && t.bytes().all(|b| b.is_ascii_alphanumeric())
            && Network::ALL.iter().any(|&n| {
                faraday_bip::address::is_address_prefix(t, n)
                    || capitals
                        && faraday_bip::address::is_bech32_prefix(&t.to_ascii_lowercase(), n)
            });
        if whole {
            return Some(Err(Refusal::ChecksumFails));
        }
        return (is_uri && !t.is_empty()).then_some(Err(Refusal::UriMalformed));
    };
    if addr.is_valid_for_network(net.into()) {
        return Some(Ok(addr.assume_checked()));
    }
    let of = Network::ALL
        .iter()
        .copied()
        .find(|&n| addr.is_valid_for_network(n.into()))
        .unwrap_or(net);
    Some(Err(Refusal::WrongNetwork { of, here: net }))
}

/// Costs a BIP 21 read. What a search for `text` looks for: a `bitcoin:`
/// link's address, else the text as it is.
pub fn searched(text: &str) -> &str {
    faraday_codec::bip21::parse(text).map_or(text, |u| u.address)
}

/// Costs one pass over the text and an address parse of each token that
/// may be one. The addresses a file's text holds, each once.
pub fn in_text(text: &str) -> Found {
    faraday_codec::address_text::find(text)
}
