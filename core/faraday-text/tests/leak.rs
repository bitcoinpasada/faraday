//! The wipe of faraday-text's secret types, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_leak_scan::Leak;
use faraday_text::{Num, Text};

#[global_allocator]
static LEAK: Leak = Leak::new();

/// Invariant: a `Text` wipes the characters it held when it drops, the ones written in several pushes included.
/// Regression: `Text`'s `Drop` stopped zeroizing its buffer, so a dropped passphrase stayed in its freed block.
/// Owner: domain
#[test]
fn a_dropped_text_wipes_its_characters() {
    assert!(Leak::wiped(b"correct horse battery staple", || {
        let mut t = Text::of("correct horse ");
        t.push_str("battery staple");
        t
    }));
}

/// Invariant: a `Num` wipes the digits it held when it drops.
/// Regression: `Num`'s `Drop` stopped zeroizing its digits, so a dropped amount or index stayed in its block.
/// Owner: domain
#[test]
fn a_dropped_num_wipes_its_digits() {
    assert!(Leak::wiped(b"1234567890123", || Num::from_u64(
        1_234_567_890_123
    )));
}
