//! A step-flow feature of the app: Vanity address search.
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
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use faraday_text_field::Msg as FieldMsg;
pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use state::{State, Vanity};
pub use update::{Answer, Dial, Refusal, Step};

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "vanity.Vanity",
    n: 0,
}];

#[cfg(test)]
mod tests;
