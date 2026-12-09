//! The `Wipe` derive, the one way a secret type wipes (`docs/KEYS.md` §4), under the leak
//! allocator (07 §6.2, F336), as `tests/leak.rs` checks the crate's own types.
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_crypto::{Duplicate, MnemonicBytes, Secret, SeedBytes, Wipe};
use faraday_leak_scan::Leak;

#[global_allocator]
static LEAK: Leak = Leak::new();

const KEY: [u8; 32] = *b"faraday-wipe-key-0123456789abcde";

/// A secret type as a crate writes one: named fields, one declared copy.
#[derive(Wipe)]
#[wipe(duplicate)]
struct Held {
    key: [u8; 32],
    len: u8,
}

/// A tuple secret type with a generic, held to the bound its fields need.
#[derive(Wipe)]
struct Pair<T: faraday_crypto::Zeroize>(T, u16);

/// A secret enum: each variant's fields are wiped where they are.
#[derive(Wipe)]
#[wipe(duplicate)]
enum Either {
    Key([u8; 32]),
    Words { words: [u16; 4], len: u8 },
}

/// Invariant: a struct that derives `Wipe` wipes every byte it held when it drops.
/// Regression: the derive wrote a `Zeroize` that missed a field, or no `Drop`, so the key stayed in its freed block.
/// Owner: domain
#[test]
fn a_derived_struct_wipes_what_it_held() {
    assert!(Leak::wiped(&KEY, || Held { key: KEY, len: 32 }));
}

/// Invariant: a generic tuple struct that derives `Wipe` wipes its field when it drops.
/// Regression: the derive dropped the item's generics or bounds, so a wrapper over a secret did not wipe.
/// Owner: domain
#[test]
fn a_derived_generic_tuple_wipes_what_it_held() {
    assert!(Leak::wiped(&KEY, || Pair(KEY, 7)));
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
    let words = MnemonicBytes {
        words: [2047; 24],
        len: 24,
        language: 0,
    };
    assert_eq!(format!("{seed:?}"), "SeedBytes");
    assert_eq!(format!("{words:?}"), "MnemonicBytes");
    assert_eq!(format!("{:?}", Secret::new(KEY)), "Secret");
    assert_eq!(format!("{:?}", Held { key: KEY, len: 32 }), "Held");
    assert_eq!(format!("{:?}", Either::Key(KEY)), "Either");
}
