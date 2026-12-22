//! What the Tools calculators and a scanned document's review work out
//! from text: the hashes of some bytes, a descriptor's script type and
//! key origins, and what an extended key says of itself.

use bitcoin::NetworkKind;
use bitcoin::hex::FromHex;
use faraday_bip::descriptor::{origin_fingerprints, script_type};
use faraday_bip::hashes::hashes;
use faraday_bip::keys::{Network, ScriptType};
use faraday_bip::slip132::{KeyReading, decode_xpub, encode_xpub, key_facts, network_kind};

/// BIP-32 test vector 1: the master extended public key of seed
/// `000102030405060708090a0b0c0d0e0f`.
const VECTOR_1_XPUB: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";

/// The same vector's master public key, compressed.
const VECTOR_1_PUBKEY: &str = "0339a36013301597daef41fbe593a02cc513d0b55527ec2df1050e2e8ff49c85c2";

/// BIP-32 test vector 1: the identifier of that key, which is HASH160
/// of the public key above. Its first four bytes are the fingerprint
/// `3442193e` the vector states.
const VECTOR_1_IDENTIFIER: &str = "3442193e1bb70916e914552172cd4e2dbc9df811";

/// Hex of some bytes, for comparing against a published vector.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Invariant: The calculator's SHA-256d and HASH160 of some bytes are the published values: SHA-256d of nothing, and BIP-32 vector 1's key identifier.
/// Regression: HASH160 is taken over the bytes rather than their SHA-256, or SHA-256d hashes once.
/// Owner: domain
///
/// Double SHA-256 and BIP-32's identifier: the hashes a person compares
/// against a published value.
#[test]
fn the_hashes_match_the_published_vectors() {
    let empty = hashes(b"");
    assert_eq!(
        hex(&empty.sha256d),
        "5df6e0e2761359d30a8275058e299fcc0381534545f55cf43e41983f5d4c9456"
    );
    let key = Vec::<u8>::from_hex(VECTOR_1_PUBKEY).unwrap();
    assert_eq!(hex(&hashes(&key).hash160), VECTOR_1_IDENTIFIER);
}

/// Invariant: An extended private key is read as a private key, which the converter does not write out, and text that is no extended key as none.
/// Regression: The private reading is dropped, so an `xprv` is called no key and is not held back as a private key.
/// Owner: domain
#[test]
fn a_private_key_is_told_apart_from_a_public_one() {
    let xprv = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
    assert_eq!(key_facts(xprv, Network::Mainnet), KeyReading::Private);
    assert_eq!(key_facts("nonsense", Network::Mainnet), KeyReading::None);
}

/// Invariant: A descriptor's outer functions name its script type, nested Segwit before legacy `sh(`, and its key origins name the masters its keys come from, in the order it writes them.
/// Regression: The `sh(` test runs before `sh(wpkh(`, so a nested Segwit wallet is called legacy, or the origin scan stops after the first key.
/// Owner: domain
///
/// BIP-389's two-key example and a single-key `tr`.
#[test]
fn a_descriptor_states_its_script_type_and_its_masters() {
    let wsh = format!(
        "wsh(sortedmulti(2,[3442193e/48h/0h/0h/2h]{VECTOR_1_XPUB}/<0;1>/*,[73c5da0a/48h/0h/0h/2h]{VECTOR_1_XPUB}/<2;3>/*))"
    );
    assert_eq!(script_type(&wsh), Some(ScriptType::NativeSegwit));
    assert_eq!(origin_fingerprints(&wsh), ["3442193e", "73c5da0a"]);

    assert_eq!(
        script_type(&format!(
            "sh(wpkh([3442193e/49h/0h/0h]{VECTOR_1_XPUB}/0/*))"
        )),
        Some(ScriptType::NestedSegwit)
    );
    assert_eq!(
        script_type(&format!("tr([3442193e]{VECTOR_1_XPUB}/0/*)")),
        Some(ScriptType::Taproot)
    );
    assert_eq!(
        origin_fingerprints(&format!("tr([3442193e]{VECTOR_1_XPUB}/0/*)")),
        ["3442193e"]
    );
    assert_eq!(script_type("raw(deadbeef)"), None);
    assert!(origin_fingerprints("raw(deadbeef)").is_empty());
}

/// Invariant: An extended public key in any spelling is called the chain its version bytes name; a test key is called the test network the device is set to, and testnet while it is set to mainnet.
/// Regression: A test key read while set to mainnet is called mainnet, or the SLIP-132 spellings are not read for their network.
/// Owner: domain
///
/// An extended public key's version bytes say whether it is a mainnet
/// or a test-network key, in the BIP-32 spelling and in every SLIP-132
/// one. The test networks share their version bytes, so a test key
/// read while set to mainnet is called testnet, and while set to
/// signet, signet.
#[test]
fn an_extended_key_says_which_chain_it_is_for() {
    let KeyReading::Public(f) = key_facts(VECTOR_1_XPUB, Network::Mainnet) else {
        panic!("the BIP-32 vector 1 master key is an extended public key");
    };
    for (_, spelling) in &f.slip132 {
        assert_eq!(network_kind(spelling), Some(NetworkKind::Main));
    }

    let (mut xpub, _) = decode_xpub(VECTOR_1_XPUB).unwrap();
    xpub.network = NetworkKind::Test;
    let tpub = encode_xpub(&xpub, ScriptType::Legacy);
    assert!(tpub.starts_with("tpub"));
    assert_eq!(network_kind(&tpub), Some(NetworkKind::Test));
    for (setting, called) in [
        (Network::Mainnet, Network::Testnet),
        (Network::Signet, Network::Signet),
    ] {
        let KeyReading::Public(f) = key_facts(&tpub, setting) else {
            panic!("a tpub is an extended public key");
        };
        assert_eq!(f.network, called);
    }
    assert_eq!(network_kind("nonsense"), None);
}
