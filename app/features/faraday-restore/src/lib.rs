//! A step-flow feature of the app: Restore a wallet.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod config;
mod follow;
mod kind;
mod model;
mod msg;
mod present;
mod state;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_follow;
#[cfg(test)]
mod tests_path;
mod typed;
mod update;
mod vault_sheets;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

/// The fingerprint `Own::Took` carries: a parent hands Add a key's answer back by it.
pub use faraday_bip::keys::Fingerprint;
pub use kind::Kind;
pub use model::Model;
pub use msg::{Added, Count, Msg, NotAdded, NotRead, Out, Own, Press, Slot, Then};
pub use state::{Restore, State};
pub use update::{Answer, Refusal, Step};

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[follow::WALLET];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "restore.Restore",
    n: 0,
}];
