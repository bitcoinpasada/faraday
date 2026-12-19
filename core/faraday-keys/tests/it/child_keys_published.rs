//! The caution a key with published words waits on (`Keys::published_pending`), for the test
//! vectors of BIP-32, BIP-93 (codex32) and BIP-85 held on Mainnet.
#![allow(
    clippy::disallowed_methods,
    reason = "tests mint their own work token; library code does not"
)]

use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_keys::Keys;
use serde_json::Value;

const BIP32: &str = include_str!("../../../../tools/vectors/bip32/vectors.json");
const BIP93: &str = include_str!("../../../../tools/vectors/bip93/vectors.json");
const BIP85: &str = include_str!("../../../../tools/vectors/bip85/vectors.json");

/// A token for the tests' key work (`docs/COMPUTE.md` §3), counting nothing.
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

/// Every seed a vector file lists under `kind` (the whole file when `kind` is empty).
fn seeds(json: &str, kind: &str) -> Vec<Vec<u8>> {
    let all: Value = serde_json::from_str(json).expect("the vectors");
    let list = if kind.is_empty() { &all } else { &all[kind] };
    list.as_array()
        .expect("a list of vectors")
        .iter()
        .map(|v| unhex(v["seed"].as_str().expect("a seed")))
        .collect()
}

/// Invariant: A key whose seed is a BIP-32 or codex32 test vector's, or whose words are a BIP-85 test vector's child words, waits on the published-words caution on Mainnet.
/// Regression: Only BIP-39's vectors and Faraday's samples are known as published, so the other standards' test keys are held on Mainnet with no caution (main 3f6f8a738)
/// Owner: domain
#[test]
fn the_standards_test_keys_wait_on_the_caution_on_mainnet() {
    let c = compute();
    let bip32 = seeds(BIP32, "");
    let codex32 = seeds(BIP93, "secrets");
    assert_eq!((bip32.len(), codex32.len()), (4, 6));
    for seed in bip32.iter().chain(&codex32) {
        let mut keys = Keys::on(Network::Mainnet, true);
        let fp = keys.add_seed(&c, seed, "").expect("a key");
        assert_eq!(keys.published_pending(), Some(fp), "{seed:02x?}");
    }
    let bip85: Value = serde_json::from_str(BIP85).expect("the vectors");
    let children = bip85["applications"]["bip39"]
        .as_array()
        .expect("the child words");
    assert_eq!(children.len(), 3);
    for child in children {
        let words = child["mnemonic"].as_str().expect("the words");
        let mut keys = Keys::on(Network::Mainnet, true);
        let fp = keys.add_words(&c, words, "", None).expect("a key");
        assert_eq!(keys.published_pending(), Some(fp), "{words}");
    }
}
