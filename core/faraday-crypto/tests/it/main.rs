//! The integration tests of faraday-crypto, one module per subject. The
//! leak tests are a binary of their own (`tests/leak.rs`), under the leak
//! allocator.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

mod argon2;
mod hostile;
mod primitives;

/// The bytes a hex string of a published vector spells.
fn unhex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "odd hex");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
