//! The wipe of faraday-crypto's secret types, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_crypto::{MnemonicBytes, Pinned, Secret, SeedBytes, WipedBytes};
use faraday_leak_scan::Leak;

#[global_allocator]
static LEAK: Leak = Leak::new();

const SEED: [u8; 32] = *b"faraday-test-seed-0123456789abcd";

/// Invariant: a `Secret` that held bytes has wiped them from the block it freed when it drops.
/// Regression: `Secret`'s `Drop` stopped zeroizing its value, so a dropped secret left its bytes in its freed block.
/// Owner: domain
#[test]
fn a_dropped_secret_wipes_its_bytes() {
    assert!(Leak::wiped(&SEED, || Secret::new(SEED)));
}

/// Invariant: a `WipedBytes` wipes its whole block when it drops, the spare capacity past its length included.
/// Regression: the wipe went over the buffer's length alone, so a picture emptied for the next one stayed in the freed block.
/// Owner: domain
#[test]
fn a_dropped_buffer_wipes_its_spare_capacity() {
    assert!(Leak::wiped(&SEED, || {
        let mut bytes = SEED.to_vec();
        bytes.clear();
        WipedBytes::new(bytes)
    }));
}

/// Invariant: a `SeedBytes` wipes the seed it held when it drops.
/// Regression: `SeedBytes` lost its zeroizing `Drop`, so a dropped seed stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_seed_wipes_its_bytes() {
    assert!(Leak::wiped(&SEED, || SeedBytes::new(&SEED).expect("a seed of 32")));
}

/// Invariant: a `MnemonicBytes` wipes the word indices it held when it drops.
/// Regression: `MnemonicBytes` lost its zeroizing `Drop`, so a dropped mnemonic stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_mnemonic_wipes_its_indices() {
    let words: [u16; 24] = core::array::from_fn(|i| 1000 + 7 * i as u16);
    let form: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    assert!(Leak::wiped(&form, || MnemonicBytes {
        words,
        len: 24,
        language: 0,
    }));
}

/// Invariant: a `Pinned` secret's pages are wiped before they are released when it drops.
/// Regression: `Pinned`'s `Drop` released its pages without erasing them, so the secret stayed in the freed pages.
/// Owner: domain
#[test]
fn a_dropped_pinned_secret_wipes_its_pages() {
    assert!(Leak::wiped(&SEED, || Pinned::new(SEED)));
}
