//! A step-flow feature of the app: the OTS check.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.

#![warn(missing_docs)]

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod present;
mod read;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use read::{HashName, Why};
pub use state::{
    BlockFacts, Field, FileGiven, Item, Named, OtsCheck, ResultShown, State, Verdict, Which,
};
pub use update::{Answer, Refusal, Step};

/// Hashing a file over a few MiB.
pub const HASH: JobKind = JobKind("ots_check.hash");
/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[HASH];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "ots_check.OtsCheck",
    n: 0,
}];
