//! Bitcoin's key standards: BIP-39 mnemonics, BIP-32 keys,
//! BIP-44/49/84/86 accounts and addresses, SLIP-132 and BIP-380
//! descriptor checksums, BIP-85 child mnemonics, SLIP-39, codex32 (BIP-93),
//! MuSig2 (BIP-327), silent payments (BIP-352), aezeed,
//! BSMS (BIP-129), Coldcard files and policy compiling.
//!
//! Design:
//!
//! - **Word indices, not text.** A committed mnemonic word is a `u16` in
//!   `0..2048`. [`bip39::Mnemonic`] is a fixed-size, stack-allocated,
//!   zeroizing value; no heap text type ever holds a mnemonic, seed or
//!   entropy. Text appears only at the edges: `&'static str` from the
//!   embedded wordlists for display, and `&str` typed input for parsing.
//! - **In-house SLIP-39 too.** [`slip39`] writes Shamir backup the same
//!   way, over its own 1024-word list. What it recovers is a master
//!   secret, which is the BIP-32 seed itself and not BIP-39 entropy.
//! - **In-house BIP-39.** The algorithm is small, and the explorer tools
//!   need intermediate values (checksum bits, final-word candidates) that a
//!   library hides. The `bip39` crate is a dev-dependency used to
//!   cross-check every language and vector.
//! - **No Unicode tables on the device.** Wordlists are embedded already
//!   NFKD-normalized, and passphrases are restricted to printable ASCII,
//!   which NFKD leaves unchanged. Seed derivation therefore needs no
//!   normalization code.
//! - **rust-bitcoin for keys and addresses.** [`keys`] wraps
//!   `bitcoin::bip32` so that private material never gains `Debug`,
//!   `Clone` or a text form and is erased on drop. Extended public keys,
//!   addresses and descriptors are not secrets and are ordinary `String`s
//!   in [`account`], [`slip132`] and [`descriptor`].
//!
//! - **Multi-party signing by hand.** [`musig`] writes BIP-327's rounds
//!   over the curve primitives, because no `bitcoin` release this tree
//!   can pin carries the module. It is checked against the published
//!   vectors.
//!
//! - **Codex32 in house.** [`codex32`] writes BIP 93's checksum,
//!   header and GF(32) interpolation over the same fixed-size zeroizing
//!   types, so a master seed and its shares never reach a heap string.
//!
//! The crate is `no_std`; `bitcoin` needs `alloc`, so heap allocation
//! exists but is confined to non-secret data. `tools/lint-secrets.sh`
//! keeps the files that hold secrets free of heap text (its header lists them).

#![no_std]
// clippy.toml has the refusal; this crate holds public
// data besides keys, so only its secret files turn the refusal on, each with
// its own `#![cfg_attr(not(test), warn(clippy::disallowed_methods))]`.
#![allow(
    clippy::disallowed_methods,
    reason = "only the secret files turn the refusal on, each with its own warn"
)]

extern crate alloc;

#[cfg(test)]
#[global_allocator]
static LEAK: faraday_leak_scan::Leak = faraday_leak_scan::Leak::new();

pub mod account;
pub mod address;
pub mod aez;
pub mod aezeed;
pub mod base64;
pub mod bip39;
pub mod bip85;
pub mod bsms;
pub mod codex32;
pub mod coldcard;
pub mod compile;
pub mod core_import;
pub mod descriptor;
pub mod diceware;
pub mod electrum;
pub mod hangul;
pub mod hashes;
pub mod json;
mod json_quote;
pub mod kana;
pub mod keys;
pub mod multisig_config;
pub mod musig;
pub mod origin;
pub mod policy;
pub mod silent;
pub mod silent_wallet;
pub mod slip132;
pub mod slip39;
pub mod spend;
pub mod tapmulti;
pub mod vanity;
pub mod wif;
pub mod wordlists;
pub mod xkey;

/// The rust-bitcoin version this crate is built against, re-exported so
/// callers use the same types without a second dependency.
pub use bitcoin;

/// The rust-miniscript version this crate is built against, re-exported
/// for the same reason.
pub use miniscript;
