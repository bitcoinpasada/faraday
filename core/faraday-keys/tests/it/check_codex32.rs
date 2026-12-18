//! The seed check's codex32 secret (`Keys::check_read_codex32`), against BIP 93's published
//! secrets (`tools/vectors/bip93/`).

use faraday_bip::codex32::Codex32;
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_keys::{Keys, identity};
use serde_json::Value;

const BIP93: &str = include_str!("../../../../tools/vectors/bip93/vectors.json");

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-keys' tests, which cannot reach faraday-core's testkit"
)]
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
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Invariant: A codex32 secret read into the seed check is the master seed BIP 93 publishes for it (every published secret, in either case), and the key kept from the check carries the secret's set (threshold, identifier); a share alone and a string whose checksum fails are refused and leave no key held.
/// Regression: The seed check read a codex32 secret as words, or kept it as a bare master seed with no set, or took a share alone as a key.
/// Owner: domain
#[test]
fn a_codex32_secret_read_by_the_check_is_its_published_seed() {
    let c = compute();
    let v: Value = serde_json::from_str(BIP93).unwrap();
    for case in v["secrets"].as_array().unwrap() {
        let string = case["string"].as_str().unwrap();
        let seed = unhex(case["seed"].as_str().unwrap());
        let want = identity::fingerprint_of_seed(&c, &seed).unwrap();
        for given in [string.to_lowercase(), string.to_uppercase()] {
            let mut keys = Keys::on(Network::Mainnet, true);
            let facts = keys.check_read_codex32(&c, &given).unwrap();
            assert_eq!(facts.fingerprint, want, "vector {}", case["vector"]);
            assert_eq!(facts.words, None);
            assert_eq!(keys.check_keep(&c, "").unwrap(), want);
            let set = keys.info(0).and_then(|k| k.codex32.as_ref()).unwrap();
            let parsed = Codex32::parse(string).unwrap();
            assert_eq!(set.threshold, parsed.threshold());
            assert_eq!(set.identifier, parsed.identifier());
        }
    }
    // BIP 93's second vector: share A of a 2-of-n set, too few alone.
    let share = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
    let mut keys = Keys::on(Network::Mainnet, true);
    assert!(keys.check_read_codex32(&c, share).is_err());
    assert!(keys.check_facts().is_none());
    let mut broken = String::from(v["secrets"][0]["string"].as_str().unwrap());
    broken.pop();
    broken.push('q');
    assert!(keys.check_read_codex32(&c, &broken).is_err());
    assert!(keys.check_facts().is_none());
}
