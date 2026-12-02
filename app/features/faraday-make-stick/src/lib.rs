//! A step-flow feature of the app: the Starter's make-stick flow.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.

#![warn(missing_docs)]

#![expect(dead_code, reason = "the fields are read once the bodies are written")]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod present;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use state::{MakeStick, State};
pub use update::{Answer, Refusal, Step};

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The make-stick flow.
    Make,
}

/// The kernel jobs this feature starts: none.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock: none.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "make_stick.Make",
    n: 0,
}];
