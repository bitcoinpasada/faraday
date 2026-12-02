//! SeedSigner's "Test SeedQRs" (`tools/vectors/seedqr`): each key's words,
//! its SeedQR digit stream and its CompactSeedQR bytes, in both directions.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_codec::seedqr::{
    encode_compact, encode_seedqr, from_digits, from_entropy, to_digits, to_entropy,
};
use faraday_crypto::work::Compute;

const VECTORS: &str = include_str!("../../../tools/vectors/seedqr/vectors.json");

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Invariant: every key of the vector file gives the file's digit stream and compact bytes, and each reads back to the same words.
/// Regression: a wrong index-to-digits order or entropy packing would make the SeedQR Faraday shows unreadable by SeedSigner, or read a SeedSigner code as another key.
/// Owner: domain
#[test]
fn every_published_seedqr_is_written_and_read_back() {
    let c = Compute::unchecked();
    let v: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    let entries = v["vectors"].as_array().unwrap();
    assert!(!entries.is_empty());
    for e in entries {
        let words = e["words"].as_str().unwrap();
        let digits = e["digits"].as_str().unwrap();
        let compact = unhex(e["compact"].as_str().unwrap());
        let m = Mnemonic::parse(&c, Language::English, words).unwrap();

        assert_eq!(
            to_digits(&m).expose().as_bytes(),
            digits.as_bytes(),
            "{words}"
        );
        assert_eq!(to_entropy(&m).expose().as_bytes(), &compact[..], "{words}");

        let from_d = from_digits(digits.as_bytes(), Language::English).unwrap();
        assert_eq!(from_d.indices(), m.indices(), "{words}");
        let from_e = from_entropy(&compact, Language::English).unwrap();
        assert_eq!(from_e.indices(), m.indices(), "{words}");

        // Both codes draw.
        assert!(encode_seedqr(&c, &m).is_ok(), "{words}");
        assert!(encode_compact(&c, &m).is_ok(), "{words}");
    }
}
