//! The integration tests of faraday-keys, one module per subject (07 §2.6); the leak tests stay a
//! binary of their own, for their allocator.
#![allow(
    clippy::disallowed_methods,
    reason = "tests mint their own work token and keys; library code does not"
)]

mod check_codex32;
mod child_keys_published;
mod codex32;
mod core_wallet;
mod electrum_key;
mod gpg_entry;
mod hostile;
mod hsm_secret;
mod operations;
mod round_trips;
mod saved_identity;
mod self_test_gate;
mod slip39_set;
mod split_facts;
mod vault;
mod vault_contents_fixes;
mod vault_keyed;
mod xprv_read;
