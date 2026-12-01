//! A silent payments receiver over the keys BIP-352's published vectors give, which no seed
//! gives: a feature's test checks a payment against the vectors through it, as the feature's own
//! receiver (`faraday-keys`, derived from a seed) cannot be made from them. Over the domain
//! crates only.
#![expect(
    clippy::disallowed_types,
    reason = "the test kit builds keys directly and stays out of every shipped binary (docs/KEYS.md)"
)]

use faraday_bip::bitcoin::Transaction;
use faraday_bip::bitcoin::secp256k1::{All, PublicKey, Secp256k1, SecretKey};
use faraday_bip::keys::Network;
use faraday_bip::silent::{Error, Payment, Receiver};

/// The receiver of one vector's scan and spend keys, on mainnet.
pub struct VectorReceiver {
    receiver: Receiver,
    secp: Secp256k1<All>,
}

impl VectorReceiver {
    /// The receiver of the vector's scan and spend private keys, as the file gives them.
    pub fn new(scan: &[u8], spend: &[u8]) -> VectorReceiver {
        let secp = Secp256k1::new();
        let scan = SecretKey::from_slice(scan).expect("the vector's scan key");
        let spend = SecretKey::from_slice(spend).expect("the vector's spend key");
        VectorReceiver {
            receiver: Receiver::new(scan, spend.public_key(&secp), Network::Mainnet),
            secp,
        }
    }

    /// The scan public key.
    pub fn scan_public_key(&self) -> PublicKey {
        self.receiver.scan_public_key(&self.secp)
    }

    /// The spend public key.
    pub fn spend_public_key(&self) -> PublicKey {
        self.receiver.spend_public_key()
    }

    /// The payments `tx` makes to these keys under `labels`, its inputs' scripts being `scripts`.
    pub fn payments_in(
        &self,
        tx: &Transaction,
        scripts: &[&[u8]],
        labels: &[u32],
    ) -> Result<Vec<Payment>, Error> {
        faraday_bip::silent::find_payments(&self.secp, &self.receiver, tx, scripts, labels)
    }
}
