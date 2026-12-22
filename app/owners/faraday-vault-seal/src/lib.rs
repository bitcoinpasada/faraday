//! A shared owner (feature): the seal at a lock (Job::seal).
//! Section 09 §4.4 and §4.5: the feature's shape, `impl shared::Owner` where it is a top state,
//! its `Press`; the vaults and the settings re-export the kernel's `Page`.
//!
//! Built: the seal of every changed open vault at a lock, one at a time, into the Outbox, and the
//! outcomes carried across it. The store is the vault composite's, so the steps are plain
//! functions that take it (`lock`, `lock_one`, `drive`) and the composite calls them.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod amounts;
mod model;
mod msg;
pub mod nonces;
mod outcome;
mod page;
pub mod plan;
pub mod plan_copy;
#[cfg(test)]
mod plan_tests;
mod present;
mod run;
pub mod seals;
mod state;
#[cfg(test)]
mod tests;
mod update;
mod words;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use outcome::{How, Kept, Outcome, Outcomes, SEALED, Why};
pub use run::{Cannot, SealWork, cannot_seal};
pub use state::{State, Target};
pub use update::{awaits_close, drive, give_up, is_sealing, lock, lock_one};
pub use words::Stopped;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct VaultSeal;

/// The seal job: the one job that runs to its end at a lock (05 §7.2).
pub const SEAL: JobKind = JobKind("vault-seal.seal");

/// The kinds of jobs the feature runs.
pub const JOBS: &[JobKind] = &[SEAL];
/// What the feature carries through a lock.
pub const CARRY: &[CarryName] = &[SEALED, amounts::WAITING];
/// Where each page and sheet remembers its scroll.
pub const ANCHORS: &[Anchor] = &[];
