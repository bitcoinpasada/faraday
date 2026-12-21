//! The wipe of faraday-crypto's secret types and of the `Wipe` derive, the one way a secret type
//! wipes (`docs/KEYS.md` §4), under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_crypto::{Duplicate, MnemonicBytes, Pinned, Secret, SeedBytes, Wipe, WipedBytes};
use faraday_leak_scan::Leak;

#[global_allocator]
static LEAK: Leak = Leak::new();

const SEED: [u8; 32] = *b"faraday-test-seed-0123456789abcd";

const KEY: [u8; 32] = *b"faraday-wipe-key-0123456789abcde";

/// A secret type as a crate writes one: named fields, one declared copy.
#[derive(Wipe)]
#[wipe(duplicate)]
struct Held {
    key: [u8; 32],
    len: u8,
}

/// A secret enum: each variant's fields are wiped where they are.
#[derive(Wipe)]
#[wipe(duplicate)]
enum Either {
    Key([u8; 32]),
    Words { words: [u16; 4], len: u8 },
}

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

/// Invariant: an enum that derives `Wipe` wipes the fields of the variant it holds when it drops.
/// Regression: the derive's `Zeroize` matched no variant's fields, so the key stayed in its freed block.
/// Owner: domain
#[test]
fn a_derived_enum_wipes_its_variant() {
    assert!(Leak::wiped(&KEY, || Either::Key(KEY)));
}

/// Invariant: `duplicate` gives a second copy with the same contents, and that copy wipes on drop as the first does.
/// Regression: the declared copy left a field out, or was a plain copy that freed its bytes unwiped.
/// Owner: domain
#[test]
fn a_duplicate_copies_and_wipes() {
    let first = Held { key: KEY, len: 32 };
    let copy = first.duplicate();
    assert_eq!((copy.key, copy.len), (KEY, 32));
    let words = Either::Words {
        words: [1, 2, 3, 2047],
        len: 4,
    };
    let Either::Words { words: w, len } = Duplicate::duplicate(&words) else {
        panic!("the copy changed variant");
    };
    assert_eq!((w, len), ([1, 2, 3, 2047], 4));
    assert!(Leak::wiped(&KEY, || first.duplicate()));
}

/// Invariant: a secret type's `Debug` prints its name and none of what it holds.
/// Regression: a `{:?}` of a seed, a mnemonic or a held key printed its bytes into a log or a panic message.
/// Owner: domain
#[test]
fn debug_prints_the_name_alone() {
    let seed = SeedBytes::new(&KEY).expect("a seed of 32");
    assert_eq!(format!("{seed:?}"), "SeedBytes");
    assert_eq!(format!("{:?}", Either::Key(KEY)), "Either");
}
