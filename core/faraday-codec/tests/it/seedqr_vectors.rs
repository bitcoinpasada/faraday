//! SeedSigner's "Test SeedQRs" (`tools/vectors/seedqr`): each key's words,
//! its SeedQR digit stream and its CompactSeedQR bytes, in both directions.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_codec::decode::decode_luma;
use faraday_codec::qr::{QUIET_ZONE, QrMatrix};
use faraday_codec::seedqr::{
    encode_compact, encode_seedqr, from_digits, from_entropy, to_digits, to_entropy,
};
use faraday_crypto::work::Compute;

const VECTORS: &str = include_str!("../../../../tools/vectors/seedqr/vectors.json");

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// What a QR matrix reads back as, by the decoder a camera frame goes through.
fn read_back(c: &Compute, matrix: &QrMatrix) -> Vec<u8> {
    let (w, h, px) = matrix.to_luma(4, QUIET_ZONE);
    let found = decode_luma(c, w, h, &px);
    assert_eq!(found.len(), 1, "one code in the picture");
    found[0].bytes.to_vec()
}

/// Invariant: every key of the vector file, and nothing else in an entry, gives the file's digit stream and compact bytes, and each reads back to the same words.
/// Regression: a wrong index-to-digits order or entropy packing would make the SeedQR Faraday shows unreadable by SeedSigner, or read a SeedSigner code as another key.
/// Owner: domain
#[test]
fn every_published_seedqr_is_written_and_read_back() {
    let c = Compute::unchecked();
    let v: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    // A key or field the test does not read is a vector it would leave unchecked.
    let top: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(top, ["source", "vectors"]);
    let entries = v["vectors"].as_array().unwrap();
    assert!(!entries.is_empty());
    for e in entries {
        let mut fields: Vec<&str> = e.as_object().unwrap().keys().map(String::as_str).collect();
        fields.sort_unstable();
        assert_eq!(fields, ["compact", "digits", "words"], "{e}");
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

        // The pictures Faraday draws read back as the file's digits and bytes.
        let seedqr = encode_seedqr(&c, &m).unwrap();
        assert_eq!(read_back(&c, &seedqr), digits.as_bytes(), "{words}");
        let compact_qr = encode_compact(&c, &m).unwrap();
        assert_eq!(read_back(&c, &compact_qr), compact, "{words}");
    }
}
