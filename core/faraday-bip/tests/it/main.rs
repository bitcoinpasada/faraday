//! The integration tests of faraday-bip, one module per subject.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

mod accounts;
mod aez;
mod api;
mod bip32;
mod bip387;
mod bip85;
mod bsms;
mod calculators;
mod codex32;
mod codex32_correct;
mod codex32_sheets;
mod coldcard;
mod common;
mod core_accounts;
mod core_addresses;
mod core_bip392;
mod core_bip87;
mod core_import;
mod core_miniscript;
mod crosscheck;
mod descriptor;
mod diceware;
mod electrum;
mod hostile;
mod json;
mod key_reads;
mod liana_shapes;
mod long_keys;
mod miniscript;
mod musig;
mod origin;
mod policy_key_path;
mod readings;
mod repeated_keys;
mod silent;
mod slip132;
mod slip39;
mod text_search;
mod vanity;
mod vectors;
mod wallet_id;
mod wallets_fixes;
mod wif;
mod wordlists;
mod written_keys;
