//! Secret wrapper types and thin wrappers over vetted hash primitives.
//!
//! This is the bottom crate of Faraday's core. It has three jobs:
//!
//! - [`Secret`]: hold a value that must be wiped from memory when it is no
//!   longer needed, and make accidental leaks (formatting, cloning,
//!   serialising) impossible by construction.
//! - [`Pinned`]: hold a long-lived secret on pages of its own that the
//!   kernel is asked not to write to swap. Its five small
//!   `unsafe` blocks — the page-aligned allocation, its release, the two
//!   dereferences and the `mlock`/`munlock` pair — are
//!   the crate's audited `unsafe` and the only `unsafe` in the core. The syscalls
//!   themselves are behind the `pin-pages` feature, which the desktop
//!   and Pi shells turn on and the browser and Android builds leave off.
//! - Hashes and KDFs: [`sha256`], [`sha512`], [`hmac_sha256`], [`hmac_sha512`],
//!   [`pbkdf2_hmac_sha256`], [`pbkdf2_hmac_sha512`], [`blake2b`] and
//!   [`scrypt`] are the only entry points the rest of the core uses, so
//!   the choice of implementation (RustCrypto today, for the first
//!   six) is confined to this crate. scrypt is written here: it has one
//!   caller, LND's aezeed, and is small enough that a crate would cost
//!   more than it saves.
//! - [`date`]: civil dates against day counts since 1970-01-01.
//! - [`work`]: [`work::Compute`], the token a costly function takes,
//!   which carries the counter the application notes that work with
//!   (`docs/COMPUTE.md` §2), and the kinds of work ([`work::Work`]).
//!
//! The crate is `no_std` and allocates for one reason
//! only: to give a long-lived secret whole pages of its own, so that
//! they can be pinned. Nothing else here takes an allocation. It has no random number
//! generator: entropy is handed in by the shell.
//! Signing and curve operations are deliberately absent for now; they
//! arrive with the `secp256k1` decision.

#![no_std]
// Test code copies freely: the refusal in clippy.toml is for what ships.
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "tests and examples mint their own work token and keys; library code does not"
    )
)]

extern crate alloc;
// The `Wipe` derive names this crate by its path, here as in every crate that uses it.
extern crate self as faraday_crypto;

mod argon2;
mod blake2b;
mod crc32;
pub mod date;
mod duplicate;
mod hash;
pub mod hex;
mod pinned;
mod scrypt;
mod secret;
pub mod work;

pub use argon2::{
    Cost as Argon2Cost, DEVICE_PARAMS as ARGON2_DEVICE_PARAMS, Error as Argon2Error,
    FileCost as Argon2FileCost, MIN_PARAMS as ARGON2_MIN_PARAMS,
    StretchError as Argon2StretchError, argon2, argon2id,
};
pub use blake2b::{MAX_OUT as BLAKE2B_MAX_OUT, blake2b};
pub use crc32::crc32;
pub use duplicate::Duplicate;
pub use faraday_crypto_derive::Wipe;
pub use hash::{
    HKDF_SHA256_MAX, PBKDF2_STEP, hkdf_sha256, hkdf_sha256_expand, hmac_sha256, hmac_sha512,
    pbkdf2_hmac_sha256, pbkdf2_hmac_sha256_block, pbkdf2_hmac_sha512, sha256, sha256_whole, sha512,
    sha512_again, sha512_into,
};
pub use pinned::{Pinned, Plain, Pod, pin_failure_to_report};
pub use scrypt::{Error as ScryptError, scrypt};
pub use secret::{MAX_MNEMONIC_WORDS, MAX_SEED_LEN, MnemonicBytes, Secret, SeedBytes, WipedBytes};
pub use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};
