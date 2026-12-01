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

/// A PSBT a person could send to pay the silent payments address `address` (any label): one
/// native SegWit input of a fixed key, finalized, stating the output it spends, and one taproot
/// output of 1000 sats made as BIP-352's sender makes it. The sender's keys are fixed test keys.
pub fn psbt_paying(address: &str) -> Vec<u8> {
    use faraday_bip::bitcoin::psbt::Psbt;
    use faraday_bip::bitcoin::{
        Amount, CompressedPublicKey, OutPoint, ScriptBuf, Sequence, TxIn, TxOut, Txid, Witness,
        absolute::LockTime, consensus::encode::serialize, transaction::Version,
    };
    use faraday_bip::silent::{SendKey, decode_address, sender_outputs};

    let secp = Secp256k1::new();
    let (_, scan, spend) = decode_address(address).expect("a silent payments address");
    let key = SecretKey::from_slice(&[7u8; 32]).expect("a key");
    let public = CompressedPublicKey(key.public_key(&secp));
    let txid: Txid = "09".repeat(32).parse().expect("a txid");
    let outpoint = OutPoint::new(txid, 0);
    let flat: [u8; 36] = serialize(&outpoint).try_into().expect("36 bytes");
    let keys = [SendKey {
        key,
        taproot: false,
    }];
    let paid = sender_outputs(&secp, &keys, &[flat], &scan, &[spend]).expect("an output key");
    let mut script = vec![0x51, 0x20];
    script.extend(paid[0]);
    let tx = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: outpoint,
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(1000),
            script_pubkey: ScriptBuf::from_bytes(script),
        }],
    };
    let mut psbt = Psbt::from_unsigned_tx(tx).expect("an unsigned transaction");
    psbt.inputs[0].witness_utxo = Some(TxOut {
        value: Amount::from_sat(100_000),
        script_pubkey: ScriptBuf::new_p2wpkh(&public.wpubkey_hash()),
    });
    psbt.inputs[0].final_script_witness = Some(Witness::from_slice(&[
        vec![0x30; 71],
        public.to_bytes().to_vec(),
    ]));
    psbt.serialize()
}
