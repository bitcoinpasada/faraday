//! A step-flow feature of the app: Krux codes.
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
mod rules;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use read::{Landing, OpenFailure, Read, Stage};
pub use rules::{
    COUNT_ASKED, Code, DEPTH_MAX, IdChoice, Options, Problem, is_note_text, side, sizes, unhex,
};
pub use state::{Krux, Made, Said, Slot, Source, State};
pub use update::{Answer, Refusal, Step};

/// The feature runs no job.
pub const JOBS: &[JobKind] = &[];
/// The feature carries nothing across a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "krux.KefTool",
    n: 0,
}];

#[cfg(test)]
mod tests;
