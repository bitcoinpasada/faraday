//! faraday-psbt's integration tests, one binary (docs/spec/07-tests.md §2.6), one module per
//! subject. The leak test is `tests/leak.rs`, a binary of its own for its allocator.

// The examples are standalone programs that include the shared builder;
// the tests include the same files, so a file is loaded as a module more
// than once on purpose.
#![allow(
    clippy::duplicate_mod,
    reason = "the example files are also compiled into the test binary"
)]

mod bip322_full_variant;
mod bip375;
mod bips;
mod bump;
mod common;
mod diff;
mod finalize_checks;
mod fixtures;
mod hostile;
mod inspect;
mod leaf_wallet;
mod message;
mod miniscript;
mod multisig;
mod musig;
mod nonce;
mod published_sighash;
mod registered;
mod satisfaction;
mod sign;
mod signature_origins;
mod signer;
mod spend_signing_fixes;
mod sweep;
mod tapmulti;
mod transaction;
mod vectors;
mod verify;
mod wallet_fixtures;
