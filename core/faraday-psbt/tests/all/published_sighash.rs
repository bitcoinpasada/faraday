//! BIP-341's published key-path spends (`tools/vectors/sighash/`): the
//! witnesses the BIP gives are put on its transaction as final witnesses and
//! Faraday's signature check (`verify_signatures`) works out each taproot
//! signature hash itself, from the spent outputs and the hash type the
//! signature carries.

use std::path::PathBuf;

use bitcoin::consensus;
use bitcoin::{Amount, ScriptBuf, Transaction, TxOut, Witness};
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_psbt::verify::{Verdict, verify_signatures};
use faraday_psbt::{Context, Psbt};
use serde_json::Value;

use crate::common::unhex;

fn vector(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors/sighash")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("the vectors")).unwrap()
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_else(|| panic!("{key}"))
}

/// Invariant: Every BIP-341 key-path witness the BIP publishes, put on the BIP's transaction as the input's final witness, is found valid by the signature check, whatever hash type it carries, so the taproot signature hash the check works out from the spent outputs is the BIP's.
/// Regression: The taproot signature hash is worked out over the wrong spent outputs or hash type, so a valid taproot signature is shown as invalid, or a wrong one as valid.
/// Owner: domain
#[test]
fn bip341s_published_key_path_witnesses_verify() {
    let file = vector("bip341-wallet-test-vectors.json");
    let c = Compute::unchecked();
    let ctx = Context {
        network: Network::Mainnet,
        keys: &[],
        wallets: &[],
        musig_session: None,
    };
    let mut checked = 0;
    for case in file["keyPathSpending"].as_array().expect("cases") {
        let tx: Transaction =
            consensus::deserialize(&unhex(text(&case["given"], "rawUnsignedTx"))).unwrap();
        let spent: Vec<TxOut> = case["given"]["utxosSpent"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| TxOut {
                value: Amount::from_sat(u["amountSats"].as_u64().unwrap()),
                script_pubkey: ScriptBuf::from_bytes(unhex(text(u, "scriptPubKey"))),
            })
            .collect();
        for spend in case["inputSpending"].as_array().unwrap() {
            let ty = spend["given"]["hashType"].as_u64().unwrap();
            let index = spend["given"]["txinIndex"].as_u64().unwrap() as usize;
            let witness: Vec<Vec<u8>> = spend["expected"]["witness"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| unhex(w.as_str().unwrap()))
                .collect();
            // Every input carries its spent output, so the check has all
            // the prevouts; the input under test carries the witness.
            let mut inner = bitcoin::Psbt::from_unsigned_tx(tx.clone()).unwrap();
            for (input, out) in inner.inputs.iter_mut().zip(&spent) {
                input.witness_utxo = Some(out.clone());
            }
            inner.inputs[index].final_script_witness = Some(Witness::from_slice(&witness));
            let psbt = Psbt::parse_bytes(&c, &inner.serialize()).expect("a PSBT");
            let found: Vec<Verdict> = verify_signatures(&psbt, &ctx)
                .into_iter()
                .filter(|i| i.index == index)
                .flat_map(|i| i.signatures)
                .map(|s| s.verdict)
                .collect();
            assert_eq!(found, vec![Verdict::Valid], "input {index}, hash type {ty}");
            checked += 1;
        }
    }
    assert!(checked > 0);
}
