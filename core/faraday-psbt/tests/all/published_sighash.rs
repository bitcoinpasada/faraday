//! The published signature hashes (`tools/vectors/sighash/`): Bitcoin Core's
//! legacy ones, BIP-143's and BIP-341's key-path ones, and BIP-341's output
//! keys, addresses and control blocks, each read from the vector file and
//! worked out with the `bitcoin` crate's sighash and taproot code that
//! Faraday signs through.

use std::path::PathBuf;

use faraday_psbt::bitcoin::consensus;
use faraday_psbt::bitcoin::hashes::{Hash, sha256d};
use faraday_psbt::bitcoin::key::XOnlyPublicKey;
use faraday_psbt::bitcoin::opcodes::all::OP_CODESEPARATOR;
use faraday_psbt::bitcoin::script::Instruction;
use faraday_psbt::bitcoin::secp256k1::Secp256k1;
use faraday_psbt::bitcoin::sighash::{EcdsaSighashType, Prevouts, SighashCache, TapSighashType};
use faraday_psbt::bitcoin::taproot::{LeafVersion, TaprootBuilder, TaprootSpendInfo};
use faraday_psbt::bitcoin::{Address, Amount, KnownHrp, ScriptBuf, Transaction, TxOut};
use serde_json::Value;

use crate::common::{hex, unhex};

fn vector(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors/sighash")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("the vectors")).unwrap()
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_else(|| panic!("{key}"))
}

/// Invariant: Each of Bitcoin Core's legacy signature hashes over its random transaction, script, input and hash type is the one Core's file gives, `SIGHASH_SINGLE` past the last output included.
/// Regression: A legacy sighash is worked out over the wrong script (a code separator kept) or the wrong hash type, so a signature made for a legacy input commits to something else than the transaction.
/// Owner: domain
#[test]
fn bitcoin_cores_legacy_signature_hashes_are_those_the_signer_works_out() {
    let file = vector("core-sighash.json");
    let rows = file.as_array().expect("an array");
    let (mut headers, mut checked, mut skipped) = (0, 0, 0);
    for row in rows {
        let row = row.as_array().expect("a row");
        if row.len() == 1 {
            headers += 1;
            continue;
        }
        assert_eq!(row.len(), 5, "a row of five");
        let tx: Transaction = consensus::deserialize(&unhex(row[0].as_str().unwrap())).unwrap();
        let script = ScriptBuf::from_bytes(unhex(row[1].as_str().unwrap()));
        let index = row[2].as_u64().unwrap() as usize;
        let hash_type = row[3].as_i64().unwrap() as i32 as u32;
        // Core writes a uint256 byte-reversed.
        let mut want = unhex(row[4].as_str().unwrap());
        want.reverse();
        let got = SighashCache::new(&tx)
            .legacy_signature_hash(index, &script, hash_type)
            .unwrap_or_else(|e| panic!("row {checked}: {e}"));
        // Core removes every OP_CODESEPARATOR from the script first; the
        // `bitcoin` crate does not, and Faraday refuses to sign such a
        // legacy input (`Reason::CodeSeparator`). Those rows are named here
        // by the rule, not compared: one the crate starts to match is noticed.
        let separated = script
            .instructions()
            .any(|i| matches!(i, Ok(Instruction::Op(op)) if op == OP_CODESEPARATOR));
        // `SIGHASH_SINGLE` past the last output is the constant 1 for both.
        let single_bug = hash_type & 0x1f == 3 && index >= tx.output.len();
        if separated && !single_bug {
            assert_ne!(
                hex(got.as_byte_array()),
                hex(&want),
                "row {checked} now matches Core's with a code separator: stop skipping it"
            );
            skipped += 1;
        } else {
            assert_eq!(
                hex(got.as_byte_array()),
                hex(&want),
                "row {checked}, hash type {hash_type}"
            );
        }
        checked += 1;
    }
    assert_eq!(headers, 1, "one header row");
    assert_eq!(checked, rows.len() - headers, "every row exercised");
    assert!(skipped > 0 && skipped < checked, "{skipped} skipped");
}

/// Invariant: Each of BIP-143's example signature hashes, over its transaction, input, script code, amount and hash type, is the one the BIP gives.
/// Regression: A segwit version 0 sighash leaves out the amount, the script code or part of the hash type, so a witness signature is made over another message than the wallet shows.
/// Owner: domain
#[test]
fn bip143s_signature_hashes_are_those_the_signer_works_out() {
    let file = vector("bip143.json");
    let rows = file.as_array().expect("an array");
    for (n, row) in rows.iter().enumerate() {
        let tx: Transaction = consensus::deserialize(&unhex(text(row, "tx"))).unwrap();
        let script = ScriptBuf::from_bytes(unhex(text(row, "script_code")));
        let index = row["index"].as_u64().unwrap() as usize;
        let amount = Amount::from_sat(row["amount"].as_u64().unwrap());
        let ty = EcdsaSighashType::from_consensus(row["hash_type"].as_u64().unwrap() as u32);
        let mut message = Vec::new();
        SighashCache::new(&tx)
            .segwit_v0_encode_signing_data_to(&mut message, index, &script, amount, ty)
            .unwrap_or_else(|e| panic!("row {n}: {e}"));
        let got = sha256d::Hash::hash(&message);
        assert_eq!(
            hex(got.as_byte_array()),
            text(row, "sighash"),
            "row {n} ({})",
            text(row, "section")
        );
    }
    assert!(!rows.is_empty());
}

/// Invariant: Each of BIP-341's key-path signature hashes over its transaction, spent outputs and hash type is the one the BIP gives.
/// Regression: A taproot sighash commits to the wrong spent outputs or hash type, so a key-path signature is made over another message than the wallet shows.
/// Owner: domain
#[test]
fn bip341s_key_path_signature_hashes_are_those_the_signer_works_out() {
    let file = vector("bip341-wallet-test-vectors.json");
    let cases = file["keyPathSpending"].as_array().expect("cases");
    let mut checked = 0;
    for case in cases {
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
        assert_eq!(spent.len(), tx.input.len());
        for spend in case["inputSpending"].as_array().unwrap() {
            let index = spend["given"]["txinIndex"].as_u64().unwrap() as usize;
            let ty = TapSighashType::from_consensus_u8(
                spend["given"]["hashType"].as_u64().unwrap() as u8,
            )
            .unwrap();
            let got = SighashCache::new(&tx)
                .taproot_key_spend_signature_hash(index, &Prevouts::All(&spent), ty)
                .unwrap();
            assert_eq!(
                hex(got.as_byte_array()),
                text(&spend["intermediary"], "sigHash"),
                "input {index}"
            );
            checked += 1;
        }
    }
    let in_file: usize = cases
        .iter()
        .map(|c| c["inputSpending"].as_array().unwrap().len())
        .sum();
    assert_eq!(checked, in_file);
    assert!(checked > 0);
}

/// The leaves of a BIP-341 script tree with their depths, in the file's order.
fn leaves<'a>(tree: &'a Value, depth: u8, out: &mut Vec<(u8, &'a Value)>) {
    match tree {
        Value::Array(pair) => {
            assert_eq!(pair.len(), 2, "a branch has two children");
            for child in pair {
                leaves(child, depth + 1, out);
            }
        }
        leaf => out.push((depth, leaf)),
    }
}

/// Invariant: Each of BIP-341's output keys, merkle roots, scriptPubKeys, addresses and script-path control blocks, from an internal key and a script tree, is the one the BIP gives.
/// Regression: A taproot output key is tweaked wrongly (merkle root left out, branches ordered wrongly), so Faraday shows or signs for an address that is not the one the key controls.
/// Owner: domain
#[test]
fn bip341s_output_keys_addresses_and_control_blocks_are_those_the_bip_gives() {
    let file = vector("bip341-wallet-test-vectors.json");
    let rows = file["scriptPubKey"].as_array().expect("rows");
    let secp = Secp256k1::verification_only();
    for (n, row) in rows.iter().enumerate() {
        let internal =
            XOnlyPublicKey::from_slice(&unhex(text(&row["given"], "internalPubkey"))).unwrap();
        let tree = &row["given"]["scriptTree"];
        let mut builder = TaprootBuilder::new();
        let mut scripts = Vec::new();
        if !tree.is_null() {
            let mut found = Vec::new();
            leaves(tree, 0, &mut found);
            for (depth, leaf) in found {
                let version =
                    LeafVersion::from_consensus(leaf["leafVersion"].as_u64().unwrap() as u8)
                        .unwrap();
                let script = ScriptBuf::from_bytes(unhex(text(leaf, "script")));
                // A tree of one leaf is a leaf at depth 0.
                builder = builder
                    .add_leaf_with_ver(depth, script.clone(), version)
                    .unwrap();
                scripts.push((leaf["id"].as_u64().unwrap() as usize, script, version));
            }
        }
        let info = if tree.is_null() {
            TaprootSpendInfo::new_key_spend(&secp, internal, None)
        } else {
            builder.finalize(&secp, internal).expect("a complete tree")
        };
        let want = &row["intermediary"];
        match want["merkleRoot"].as_str() {
            Some(root) => assert_eq!(
                hex(&info.merkle_root().unwrap().to_byte_array()),
                root,
                "row {n}"
            ),
            None => assert!(info.merkle_root().is_none(), "row {n}"),
        }
        assert_eq!(
            hex(&info.output_key().to_x_only_public_key().serialize()),
            text(want, "tweakedPubkey"),
            "row {n}"
        );
        let spk = ScriptBuf::new_p2tr_tweaked(info.output_key());
        let expected = &row["expected"];
        assert_eq!(
            hex(spk.as_bytes()),
            text(expected, "scriptPubKey"),
            "row {n}"
        );
        assert_eq!(
            Address::p2tr_tweaked(info.output_key(), KnownHrp::Mainnet).to_string(),
            text(expected, "bip350Address"),
            "row {n}"
        );
        let blocks = expected["scriptPathControlBlocks"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(blocks.len(), scripts.len(), "row {n}");
        scripts.sort_by_key(|(id, ..)| *id);
        for (block, (id, script, version)) in blocks.iter().zip(&scripts) {
            let cb = info
                .control_block(&(script.clone(), *version))
                .expect("a control block");
            assert_eq!(
                hex(&cb.serialize()),
                block.as_str().unwrap(),
                "row {n} leaf {id}"
            );
        }
    }
    assert!(!rows.is_empty());
}
