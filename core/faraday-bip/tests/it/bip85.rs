//! BIP-85's own test vectors, extracted from the BIP text into
//! `tools/vectors/bip85/vectors.json` by the script beside it: the
//! child words of application 39', the HD-seed WIF, the extended
//! private key, raw hex and the two passwords.
//!
//! Every vector is derived from the one master key the BIP publishes,
//! and each application's value is compared against the one the BIP
//! states.

use crate::common::{hex, sentence};
use faraday_bip::bip39::Language;
use faraday_bip::bip85;
use faraday_bip::keys::MasterKey;
use faraday_crypto::work::Compute;
use serde_json::Value;

const VECTORS: &str = include_str!("../../../../tools/vectors/bip85/vectors.json");

fn vectors() -> Value {
    serde_json::from_str(VECTORS).unwrap()
}

fn master() -> MasterKey {
    let c = Compute::unchecked();
    MasterKey::decode(&c, vectors()["master"].as_str().unwrap()).expect("the BIP's master key")
}

/// The entries the BIP publishes for one application.
fn cases(app: &str) -> Vec<Value> {
    vectors()["applications"][app]
        .as_array()
        .unwrap()
        .to_owned()
}

fn index(case: &Value) -> u32 {
    case["index"].as_u64().unwrap() as u32
}

fn count(case: &Value, name: &str) -> usize {
    case[name].as_u64().unwrap() as usize
}

/// Invariant: BIP-85's published child mnemonics of application 39' (12, 18 and 24 English words) are the ones derived from its master key.
/// Regression: The words, language or index step of application 39's path moves, or the entropy is cut to a wrong length for the word count.
/// Owner: domain
#[test]
fn the_published_children_of_application_39() {
    let c = Compute::unchecked();
    for case in cases("bip39") {
        let words = count(&case, "words");
        let m = bip85::child_mnemonic(&c, &master(), Language::English, words, index(&case))
            .expect("a child mnemonic");
        assert_eq!(
            sentence(Language::English, m.indices()),
            case["mnemonic"].as_str().unwrap(),
            "{}",
            case["section"]
        );
    }
}

/// Invariant: BIP-85's published HD-seed WIF of application 2' is the one derived from its master key.
/// Regression: The WIF is taken from the wrong half of the derived bytes or written without its compression flag.
/// Owner: domain
#[test]
fn the_published_hd_seed_wif() {
    let c = Compute::unchecked();
    for case in cases("wif") {
        let wif = bip85::child_wif(&c, &master(), index(&case)).expect("a WIF");
        assert_eq!(wif.as_str(), case["wif"].as_str().unwrap());
    }
}

/// Invariant: BIP-85's published extended private key of application 32' is the one derived from its master key.
/// Regression: The chain code and the private key are taken in BIP-32's order rather than BIP-85's reversed one.
/// Owner: domain
#[test]
fn the_published_extended_private_key() {
    let c = Compute::unchecked();
    for case in cases("xprv") {
        let xprv = bip85::child_xprv(&c, &master(), index(&case)).expect("an xprv");
        assert_eq!(xprv.as_str(), case["xprv"].as_str().unwrap());
    }
}

/// Invariant: BIP-85's published hex entropy of application 128169' is the one derived from its master key.
/// Regression: The byte count is left out of the path, or the derived key is hashed under another label than BIP-85's.
/// Owner: domain
#[test]
fn the_published_hex_entropy() {
    let c = Compute::unchecked();
    for case in cases("hex") {
        let bytes = count(&case, "bytes");
        let out = bip85::child_hex(&c, &master(), bytes, index(&case)).expect("hex entropy");
        assert_eq!(hex(out.as_bytes()), case["entropy"].as_str().unwrap());
    }
}

/// Invariant: BIP-85's published base64 and base85 passwords are the ones derived from its master key.
/// Regression: The base85 alphabet or digit order changes, or the length is left out of the path.
/// Owner: domain
#[test]
fn the_published_passwords() {
    let c = Compute::unchecked();
    for case in cases("base64") {
        let length = count(&case, "length");
        let pwd =
            bip85::child_password_base64(&c, &master(), length, index(&case)).expect("base64");
        assert_eq!(pwd.as_str(), case["password"].as_str().unwrap());
    }
    for case in cases("base85") {
        let length = count(&case, "length");
        let pwd =
            bip85::child_password_base85(&c, &master(), length, index(&case)).expect("base85");
        assert_eq!(pwd.as_str(), case["password"].as_str().unwrap());
    }
}
