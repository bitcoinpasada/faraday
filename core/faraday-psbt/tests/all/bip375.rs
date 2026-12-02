//! BIP-375's test vectors (`tools/vectors/bip375/bip375_test_vectors.json`):
//! Faraday does not read a silent payment's PSBT, so every PSBT of the file,
//! the valid ones and the invalid ones, is refused by the reading the device
//! takes a file in with.

use std::path::PathBuf;

use faraday_crypto::work::Compute;
use faraday_psbt::Psbt;
use faraday_psbt::v2::PsbtV2;
use serde_json::Value;

/// Invariant: Every PSBT of BIP-375's vectors is refused when read as a PSBT to review or sign, and a valid one is still seen as a silent payment's (a version 2 PSBT carrying its fields) so that the refusal can say so; the version 0 reader refuses all of them.
/// Regression: A silent payment's PSBT is read as an ordinary one, its silent payment output reviewed as a plain script and signed without the ECDH shares the sender needs, or an invalid one is read as a PSBT.
/// Owner: domain
#[test]
fn every_bip375_psbt_is_refused_and_a_valid_one_is_known_as_a_silent_payments() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors/bip375/bip375_test_vectors.json");
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the vectors")).unwrap();
    let c = Compute::unchecked();
    let mut seen = 0;
    for kind in ["invalid", "valid"] {
        for entry in file[kind].as_array().expect("entries") {
            let what = entry["description"].as_str().unwrap();
            let b64 = entry["psbt"].as_str().unwrap();
            assert!(
                Psbt::read(&c, b64.as_bytes()).is_none(),
                "read as a PSBT: {kind}: {what}"
            );
            assert!(
                Psbt::parse_base64(&c, b64).is_err(),
                "version 0 reader: {kind}: {what}"
            );
            if kind == "valid" {
                let v2 = PsbtV2::parse_base64(&c, b64)
                    .unwrap_or_else(|e| panic!("valid PSBT not parsed: {what}: {e}"));
                assert!(v2.has_silent_fields(), "silent fields not seen: {what}");
            }
            seen += 1;
        }
    }
    let in_file =
        file["invalid"].as_array().unwrap().len() + file["valid"].as_array().unwrap().len();
    assert_eq!(seen, in_file);
    assert!(seen > 0);
}
