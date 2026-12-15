//! The wipe of the key-making quiz, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_bip::bip39::Language;
use faraday_key_making::Quiz;
use faraday_leak_scan::Leak;

#[global_allocator]
static LEAK: Leak = Leak::new();

/// Invariant: a `Quiz` wipes the choices that name the seed's words when it drops.
/// Regression: `Quiz`'s `Drop` stopped zeroizing, so the choices of a word being asked stayed in their block.
/// Owner: app
#[test]
fn a_dropped_quiz_wipes_its_choices() {
    let words: Vec<u16> = (0..12u16).map(|i| 200 + i * 151).collect();
    let make = || {
        Quiz::new(
            &words,
            faraday_key_making::WordList::Bip39(Language::English),
            0x5eed,
        )
    };
    let q = make();
    let form: Vec<u8> = q.choices().iter().flat_map(|w| w.to_le_bytes()).collect();
    drop(q);
    assert!(Leak::wiped(&form, make));
}
