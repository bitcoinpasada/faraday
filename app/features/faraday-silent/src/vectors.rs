//! Check a payment and the address of a wallet record against BIP-352's published vectors.
//!
//! The cases are `tools/vectors/bip352/send_and_receive_test_vectors.json`, the BIP's own file
//! (its source and hash are in that folder's README). Each receiving case's transaction is made
//! a PSBT that states every previous output, read as a person's file would be, and the check
//! answers on it with the case's own keys.

use faraday_app_test::TestView;
use faraday_bip::bitcoin::consensus::deserialize;
use faraday_bip::bitcoin::psbt::Psbt;
use faraday_bip::bitcoin::secp256k1::{Secp256k1, SecretKey};
use faraday_bip::bitcoin::{
    Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness,
    absolute::LockTime, transaction::Version,
};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::silent::Receiver;
use faraday_bip::silent_wallet::SilentWallet;
use faraday_crypto::hex::decode_vec;
use faraday_kernel::{Carried, Feature, FlowMsg, WalletId};
use faraday_psbt::transaction::Spending;
use serde_json::Value;

use crate::payment::{Checked, answer_by};
use crate::{Own, Silent};

const VECTORS: &str =
    include_str!("../../../../tools/vectors/bip352/send_and_receive_test_vectors.json");

fn unhex(v: &Value) -> Vec<u8> {
    decode_vec(v.as_str().expect("hex text")).expect("hex")
}

fn secret(v: &Value) -> SecretKey {
    SecretKey::from_slice(&unhex(v)).expect("a private key")
}

/// The case's transaction as a PSBT: its inputs finalized as the case gives them, each stating
/// the output it spends, and one taproot output for each output key the case lists.
fn psbt_of(given: &Value) -> Vec<u8> {
    let mut input = Vec::new();
    let mut spent = Vec::new();
    let mut finals = Vec::new();
    for v in given["vin"].as_array().expect("vin") {
        let txid: Txid = v["txid"].as_str().expect("txid").parse().expect("a txid");
        input.push(TxIn {
            previous_output: OutPoint::new(txid, v["vout"].as_u64().expect("vout") as u32),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness: Witness::default(),
        });
        spent.push(ScriptBuf::from_bytes(unhex(&v["prevout"]["scriptPubKey"]["hex"])));
        let sig = ScriptBuf::from_bytes(unhex(&v["scriptSig"]));
        let wit = unhex(&v["txinwitness"]);
        let wit: Witness = if wit.is_empty() {
            Witness::default()
        } else {
            deserialize(&wit).expect("a witness")
        };
        finals.push((sig, wit));
    }
    let output = given["outputs"]
        .as_array()
        .expect("outputs")
        .iter()
        .enumerate()
        .map(|(i, key)| {
            let mut script = vec![0x51, 0x20];
            script.extend(unhex(key));
            TxOut {
                value: Amount::from_sat(1_000 + i as u64),
                script_pubkey: ScriptBuf::from_bytes(script),
            }
        })
        .collect();
    let tx = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input,
        output,
    };
    let mut psbt = Psbt::from_unsigned_tx(tx).expect("an unsigned transaction");
    for (i, script) in spent.into_iter().enumerate() {
        psbt.inputs[i].witness_utxo = Some(TxOut {
            value: Amount::from_sat(100_000),
            script_pubkey: script,
        });
        let (sig, wit) = finals[i].clone();
        if !sig.is_empty() {
            psbt.inputs[i].final_script_sig = Some(sig);
        }
        if !wit.is_empty() {
            psbt.inputs[i].final_script_witness = Some(wit);
        }
    }
    psbt.serialize()
}

/// Invariant: A transaction the BIP's vectors say pays a key is answered as paying exactly the outputs they list, and one they say pays nothing is not answered as paid.
/// Regression: Check a payment reported another set of outputs than BIP-352 finds, or paid outputs where the vectors find none.
/// Owner: app
#[test]
fn a_payment_is_checked_as_bip_352_s_vectors_say() {
    let secp = Secp256k1::new();
    let cases: Vec<Value> = serde_json::from_str(VECTORS).expect("the vectors parse");
    let mut paid_cases = 0;
    for case in &cases {
        let comment = case["comment"].as_str().expect("a comment");
        for test in case["receiving"].as_array().expect("receiving") {
            let (given, expected) = (&test["given"], &test["expected"]);
            let spending = Spending::read(&psbt_of(given)).expect("a PSBT is read");
            let receiver = Receiver::new(
                secret(&given["key_material"]["scan_priv_key"]),
                secret(&given["key_material"]["spend_priv_key"]).public_key(&secp),
                Network::Mainnet,
            );
            // The change label, then the labels the case gives.
            let mut labels = vec![0];
            labels.extend(
                given["labels"]
                    .as_array()
                    .expect("labels")
                    .iter()
                    .map(|m| m.as_u64().expect("a label") as u32),
            );
            let checked = answer_by(
                &spending,
                Some(|tx: &Transaction, scripts: &[&[u8]], labels: &[u32]| {
                    faraday_bip::silent::find_payments(&secp, &receiver, tx, scripts, labels)
                }),
                &labels,
            )
            .expect("every previous output is stated");
            let found: Vec<u32> = match &checked {
                Checked::Paid(paid) => paid.iter().map(|p| p.vout).collect(),
                Checked::NotPaid | Checked::NoInputs => Vec::new(),
                Checked::Unsigned | Checked::KeyNotLoaded => {
                    panic!("{comment}: not answered as a payment: {checked:?}")
                }
            };
            if let Some(n) = expected["n_outputs"].as_u64() {
                assert_eq!(found.len(), n as usize, "{comment}: how many outputs");
                continue;
            }
            let paid_keys: Vec<Vec<u8>> = expected["outputs"]
                .as_array()
                .expect("outputs")
                .iter()
                .map(|o| unhex(&o["pub_key"]))
                .collect();
            let mut want: Vec<u32> = given["outputs"]
                .as_array()
                .expect("outputs")
                .iter()
                .enumerate()
                .filter(|(_, o)| paid_keys.contains(&unhex(o)))
                .map(|(i, _)| i as u32)
                .collect();
            let mut got = found;
            want.sort_unstable();
            got.sort_unstable();
            assert_eq!(got, want, "{comment}: the outputs paid");
            if let Checked::Paid(paid) = &checked {
                paid_cases += 1;
                assert!(
                    paid.iter().all(|p| p.sats == 1_000 + u64::from(p.vout)),
                    "{comment}: each amount is its output's"
                );
            }
        }
    }
    assert!(paid_cases > 10, "the vectors hold payments to check");
}

/// Invariant: A wallet record whose key is not loaded shows the address its two public keys give, the one BIP-352 publishes for those keys.
/// Regression: The page's unchecked address was worked out from another point or network than the record's, so it differed from the address the wallet was given.
/// Owner: app
#[test]
fn a_record_shows_the_address_the_vectors_publish_for_its_keys() {
    let secp = Secp256k1::new();
    let cases: Vec<Value> = serde_json::from_str(VECTORS).expect("the vectors parse");
    let mut shown_cases = 0;
    for case in &cases {
        let comment = case["comment"].as_str().expect("a comment");
        let Some(test) = case["receiving"].as_array().and_then(|r| r.first()) else {
            continue;
        };
        let given = &test["given"];
        let scan = secret(&given["key_material"]["scan_priv_key"]);
        let record = SilentWallet {
            network: Network::Mainnet,
            fingerprint: Fingerprint([0, 0, 0, 1]),
            account: 0,
            scan: scan.public_key(&secp),
            spend: secret(&given["key_material"]["spend_priv_key"]).public_key(&secp),
            labels: 0,
        };
        let view = TestView::device().with_silent_wallet(record);
        let cx = view.ctx();
        let mut state = <Silent as Feature>::start(&mut Carried::empty(), &cx).0;
        let _ = Silent::update(&mut state, FlowMsg::Own(Own::Wallet(WalletId::minted(0))), &cx);
        let address = state.inner().shown().and_then(|s| s.address.clone());
        let published = test["expected"]["addresses"][0].as_str().expect("an address");
        assert_eq!(address.as_deref(), Some(published), "{comment}");
        shown_cases += 1;
    }
    assert!(shown_cases > 10);
}
