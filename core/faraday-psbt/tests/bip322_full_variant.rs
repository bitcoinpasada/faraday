//! A BIP-322 full-variant signature, prefixed `ful` or `pof`, is a
//! variant Faraday does not check: it is refused as that, whatever the
//! address, before the address is asked whether it can be signed for.

use std::str::FromStr;

use faraday_psbt::bitcoin::address::{Address, NetworkUnchecked};
use faraday_psbt::message::{self, Error};
use serde_json::Value;

fn vectors() -> Value {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("tools/vectors/message/bip322-basic.json"))
        .expect("vector file");
    serde_json::from_str(&text).expect("vector json")
}

/// Invariant: A BIP-322 full-variant signature, prefixed `ful` or `pof`, is refused as a variant Faraday does not check, for every address of BIP-322's simple vectors, a script address included.
/// Regression: A BIP-322 full-variant signature got a "cannot sign for the address" format error (main 0074b6d25)
/// Owner: domain
/// Each published simple signature, its `smp` prefix taken off and a full
/// variant's put on, is told unsupported as a variant, for the p2wsh
/// address too, which a simple signature is refused for as an address.
#[test]
fn a_full_variant_signature_is_refused_as_its_variant_for_every_address() {
    let vectors = vectors();
    let cases = vectors["simple"].as_array().expect("simple");
    let mut checked = 0;
    let mut script_address = false;
    for case in cases {
        let message = case["message"].as_str().expect("message");
        let text = case["address"].as_str().expect("address");
        let address = Address::<NetworkUnchecked>::from_str(text)
            .unwrap_or_else(|e| panic!("{text}: {e}"))
            .require_network(faraday_psbt::bitcoin::Network::Bitcoin)
            .unwrap_or_else(|e| panic!("{text}: {e}"));
        script_address |= case["type"]
            .as_str()
            .expect("type")
            .starts_with("p2wsh");
        for signature in case["bip322_signatures"].as_array().expect("signatures") {
            let signature = signature.as_str().expect("signature");
            let body = signature.strip_prefix("smp").unwrap_or(signature);
            for prefix in ["ful", "pof"] {
                assert_eq!(
                    message::verify(&address, message, &format!("{prefix}{body}")),
                    Err(Error::UnsupportedVariant),
                    "{prefix} over {text}"
                );
                checked += 1;
            }
        }
    }
    assert!(script_address, "the vectors hold a script address");
    assert!(checked > 0);
}
