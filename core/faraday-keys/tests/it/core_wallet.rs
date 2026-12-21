//! The private keys of Bitcoin Core's own descriptor wallets
//! (`tools/vectors/core-wallet/`): each key passes, a wrong passphrase is
//! its own outcome, and a changed byte fails the key.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

use faraday_crypto::work::Compute;
use faraday_keys::core_wallet::{KeyVerdict, OpenError, check_encrypted_keys, check_private_key};
use faraday_text::secret::SecretText;
use zeroize::Zeroizing;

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
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

/// The records of a wallet whose key starts with the record type `name`:
/// the public key its key names and its value, and the `mkey` value.
type Pairs = Vec<(Vec<u8>, Vec<u8>)>;

fn records(wallet: &str, name: &str) -> (Pairs, Vec<u8>) {
    let path = format!(
        "{}/../../tools/vectors/core-wallet/{wallet}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("dump")).expect("json");
    let mut keys = Vec::new();
    let mut mkey = Vec::new();
    for r in json["records"].as_array().expect("records") {
        let key = unhex(r[0].as_str().expect("hex"));
        let value = unhex(r[1].as_str().expect("hex"));
        let (len, rest) = (usize::from(key[0]), &key[1..]);
        let (kind, tail) = rest.split_at(len);
        if kind == b"mkey" {
            mkey = value;
        } else if kind == name.as_bytes() {
            // 32 bytes of descriptor id, then the public key as a vector.
            assert!(matches!(tail[32], 33 | 65));
            keys.push((tail[33..].to_vec(), value));
        }
    }
    (keys, mkey)
}

/// Invariant: Every private key of a wallet Bitcoin Core wrote without a passphrase passes the check against the public key its record names.
/// Regression: The DER's offsets or the stored hash's input are read differently from Core's, so a sound key fails.
/// Owner: domain
#[test]
fn core_wallet_the_keys_of_a_plain_wallet_pass() {
    let c = compute();
    let (keys, _) = records("plain", "walletdescriptorkey");
    assert!(!keys.is_empty());
    for (pubkey, value) in keys {
        assert_eq!(
            check_private_key(&c, &pubkey, Zeroizing::new(value)),
            KeyVerdict::Pass
        );
    }
}

/// Invariant: A plain Core wallet's private key with a changed byte fails the check.
/// Regression: The stored hash is not compared, so a damaged key passes.
/// Owner: domain
#[test]
fn core_wallet_a_changed_byte_fails_a_plain_wallets_key() {
    let c = compute();
    let (keys, _) = records("plain", "walletdescriptorkey");
    let (pubkey, value) = keys[0].clone();
    // In the private key: the stored hash no longer agrees.
    let mut bad = value.clone();
    bad[20] ^= 1;
    assert_eq!(
        check_private_key(&c, &pubkey, Zeroizing::new(bad)),
        KeyVerdict::HashDiffers
    );
}

fn borrowed(keys: &[(Vec<u8>, Zeroizing<Vec<u8>>)]) -> impl Iterator<Item = (&[u8], &[u8])> {
    keys.iter().map(|(p, v)| (p.as_slice(), v.as_slice()))
}

/// Invariant: Every key of a Core wallet encrypted with a passphrase opens under it and passes, and another passphrase is told as wrong rather than as damaged keys.
/// Regression: The master key's derivation or its check value is read wrongly, so the right passphrase fails or a wrong one reads as bad keys.
/// Owner: domain
#[test]
fn core_wallet_an_encrypted_wallets_keys_open_under_its_passphrase() {
    let c = compute();
    let (keys, mkey) = records("encrypted", "walletdescriptorckey");
    let keys: Vec<_> = keys
        .into_iter()
        .map(|(p, v)| (p, Zeroizing::new(v)))
        .collect();
    let count = keys.len();
    assert!(count > 0);
    let right = SecretText::of("faraday");
    let verdicts = check_encrypted_keys(&c, &mkey, &right, borrowed(&keys)).expect("opens");
    assert_eq!(verdicts, vec![KeyVerdict::Pass; count]);

    let wrong = SecretText::of("faraday ");
    assert_eq!(
        check_encrypted_keys(&c, &mkey, &wrong, borrowed(&keys)),
        Err(OpenError::WrongPassphrase)
    );
}

/// Invariant: A changed byte in one encrypted key of a Core wallet fails that key alone.
/// Regression: One key's failure is reported for the whole wallet, or the verdicts are shifted off their keys.
/// Owner: domain
#[test]
fn core_wallet_a_changed_byte_in_an_encrypted_key_fails_that_key() {
    let c = compute();
    let (keys, mkey) = records("encrypted", "walletdescriptorckey");
    let mut keys: Vec<_> = keys
        .into_iter()
        .map(|(p, v)| (p, Zeroizing::new(v)))
        .collect();
    keys[0].1[5] ^= 1;
    let right = SecretText::of("faraday");
    let verdicts = check_encrypted_keys(&c, &mkey, &right, borrowed(&keys)).expect("opens");
    assert_ne!(verdicts[0], KeyVerdict::Pass);
    assert!(verdicts[1..].iter().all(|v| *v == KeyVerdict::Pass));
}

/// Invariant: A Core key record with an uncompressed public key (the long DER) passes, fails with a changed byte, and is malformed named by its compressed form.
/// Regression: The DER's length is taken as the compressed form's, so the long record is misread.
/// Owner: domain
#[test]
fn core_wallet_an_uncompressed_key_passes_and_a_changed_byte_fails_it() {
    let c = compute();
    let (keys, _) = records("uncompressed", "walletdescriptorkey");
    let (uncompressed, compressed): (Vec<_>, Vec<_>) =
        keys.into_iter().partition(|(pubkey, _)| pubkey.len() == 65);
    assert_eq!(uncompressed.len(), 1);
    assert!(!compressed.is_empty());
    let (pubkey, value) = uncompressed[0].clone();
    // The value is the 279-byte DER (a 3-byte length), then the hash.
    assert_eq!(value.len(), 3 + 279 + 32);
    assert_eq!(
        check_private_key(&c, &pubkey, Zeroizing::new(value.clone())),
        KeyVerdict::Pass
    );
    let mut bad = value.clone();
    bad[100] ^= 1;
    assert_ne!(
        check_private_key(&c, &pubkey, Zeroizing::new(bad)),
        KeyVerdict::Pass
    );
    // The compressed form of the same record is not the shape.
    assert_eq!(
        check_private_key(&c, &pubkey[..33], Zeroizing::new(value)),
        KeyVerdict::Malformed
    );
}

/// Invariant: A Core key record whose hash is right for its bytes but whose private key is not the public key's fails as another public key.
/// Regression: The check trusts the stored hash and never derives the public key from the private key.
/// Owner: domain
#[test]
fn core_wallet_a_private_key_with_a_right_hash_and_another_public_key_fails() {
    let c = compute();
    let (keys, _) = records("plain", "walletdescriptorkey");
    let (pubkey, value) = keys[0].clone();
    // [214][DER][hash]: change the private key (at 1 + 8), then store
    // the hash of the public key and that DER, as Core would for it.
    let mut bad = value.clone();
    bad[1 + 8 + 5] ^= 1;
    let hash = faraday_crypto::sha256(&faraday_crypto::sha256(
        &[&pubkey[..], &bad[1..215]].concat(),
    ));
    bad[215..].copy_from_slice(&hash);
    assert_eq!(
        check_private_key(&c, &pubkey, Zeroizing::new(bad)),
        KeyVerdict::PublicDiffers
    );
}
