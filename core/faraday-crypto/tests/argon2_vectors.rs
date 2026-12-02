//! The Argon2id known answer of `tools/vectors/vault-primitives/vectors.json`, which
//! argon2-cffi and OpenSSL agree on.

use faraday_crypto::{Argon2FileCost, argon2id, work::Compute};

fn unhex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "odd hex");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Invariant: Faraday's Argon2id (version 0x13, 32 bytes) over the vault's passphrase and salt gives the key the outside implementations give for every entry of the published vault-primitives vectors.
/// Regression: A change to the argon2id primitive (version, variant, output length, parameter order) gives a key other implementations do not, which no test of Faraday's own would notice.
/// Owner: domain
#[test]
fn argon2id_gives_the_published_key_for_every_entry() {
    let text = include_str!("../../../tools/vectors/vault-primitives/vectors.json");
    let root: serde_json::Value = serde_json::from_str(text).expect("vectors.json");
    let root = root.as_object().expect("object");
    // Every entry of the file is read here; a new one must be named below.
    let known = ["argon2id"];
    for k in root.keys() {
        assert!(known.contains(&k.as_str()), "entry {k} is not tested");
    }
    for k in known {
        assert!(root.contains_key(k), "entry {k} missing from the file");
    }
    let e = root["argon2id"].as_object().expect("argon2id entry");
    let fields = ["password", "salt", "memory_kib", "passes", "lanes", "key"];
    assert_eq!(e.len(), fields.len(), "argon2id has fields not read");
    let num = |f: &str| u32::try_from(e[f].as_u64().expect(f)).expect(f);
    let hex = |f: &str| unhex(e[f].as_str().expect(f));
    let cost = Argon2FileCost {
        memory_kib: num("memory_kib"),
        passes: num("passes"),
        lanes: num("lanes"),
    };
    let key =
        argon2id(&Compute::unchecked(), &cost, &hex("password"), &hex("salt")).expect("argon2id");
    #[expect(clippy::disallowed_methods, reason = "a published test key, no secret")]
    let got = key.expose().to_vec();
    assert_eq!(got, hex("key"));
}
