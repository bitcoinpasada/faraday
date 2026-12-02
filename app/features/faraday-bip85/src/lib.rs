//! A step-flow feature of the app: BIP-85 child keys.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.
#![warn(missing_docs)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod names;
mod present;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use state::{App, Bip85, State, To};
pub use update::{Answer, Refusal, Step, Toast};

/// The background jobs this feature runs: none.
pub const JOBS: &[JobKind] = &[];
/// The names this feature carries across a lock: none.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "bip85.Bip85",
    n: 0,
}];
