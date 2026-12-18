//! The identity a save into a vault keeps for a key record
//! (`Keys::saved_identity`) is the one the vault works out from the record
//! itself: a vault never shows another fingerprint than the record's.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

use faraday_bip::keys::{Fingerprint, Network};
use faraday_crypto::work::Compute;
use faraday_keys::vault::{self, RecordView};
use faraday_keys::{Keys, Part, Reveal};

/// BIP-39's published vector: 128 bits of zeros.
const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-keys' tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: ignore,
        stop: || false,
        progress: |_, _| {},
    })
}

fn ignore(_: faraday_crypto::work::Work) {}

/// What the vault works out from the record the save makes.
fn worked_out(
    c: &Compute,
    keys: &Keys,
    with_passphrase: bool,
) -> Option<([u8; 32], Fingerprint, [u8; 32])> {
    let held = keys.key_record(
        c,
        0,
        None,
        with_passphrase,
        &[],
        Reveal::VaultEntry(Part::Words),
    )?;
    let id = vault::key_record_id(RecordView::of(&held))?;
    let (fp, mid) = vault::key_identity(c, Network::Mainnet, RecordView::of(&held))?;
    Some((id, fp, mid))
}

fn agrees(c: &Compute, keys: &Keys, with_passphrase: bool) {
    let kept = keys.saved_identity(c, 0, with_passphrase).expect("kept");
    assert_eq!(Some(kept), worked_out(c, keys, with_passphrase));
}

/// Invariant: The identity a save keeps for a key with words and a passphrase is the one the vault works out from the record it writes.
/// Regression: The record is written without the passphrase while the kept fingerprint is the passphrased key's.
/// Owner: domain
#[test]
fn a_words_key_saved_with_its_passphrase_keeps_the_records_identity() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    keys.add_words_with(&c, WORDS, "TREZOR", "Savings", None)
        .expect("a key");
    agrees(&c, &keys, true);
}

/// Invariant: The identity a save keeps for a key held as a bare seed is the one the vault works out from its seed record.
/// Regression: A seed key's record id is taken from a words payload, or its fingerprint from another key.
/// Owner: domain
#[test]
fn a_seed_key_saved_keeps_the_records_identity() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    keys.add_seed(&c, &[7u8; 16], "Savings").expect("a key");
    agrees(&c, &keys, false);
}

/// Invariant: A key with a passphrase asked for the identity of a save without it has none, so a vault never shows a fingerprint its record does not have.
/// Regression: The identity is given from the passphrased key while the record is written without the passphrase.
/// Owner: domain
#[test]
fn a_passphrased_key_saved_without_its_passphrase_has_no_identity() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    keys.add_words_with(&c, WORDS, "TREZOR", "Savings", None)
        .expect("a key");
    assert_eq!(keys.saved_identity(&c, 0, false), None);
}
