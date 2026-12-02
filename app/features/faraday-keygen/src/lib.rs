//! A step-flow feature of the app: New key.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.
//!
//! Makes a BIP-39 key from the person's own entropy or this device's generator (the making is the
//! part `faraday-key-making`), adds it to the session at Lock in and ends on the quiz.
#![warn(missing_docs)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod present;
mod start;
mod state;
mod steps;
#[cfg(test)]
mod tests;
mod update;
mod why;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use start::{STARTS, Start};
pub use state::{KeyGen, State};
pub use steps::{Answer, MADE, Step};
pub use update::Refusal;
pub use why::Why;

/// The feature runs no job.
pub const JOBS: &[JobKind] = &[];
/// The feature carries nothing across a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "keygen.KeyGen",
    n: 0,
}];
