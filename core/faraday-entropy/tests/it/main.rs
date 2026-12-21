//! The integration tests of faraday-entropy, one module per subject. The
//! leak tests are a binary of their own (`tests/leak.rs`), under the leak
//! allocator.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

mod dice;
mod hostile;
mod xor;
