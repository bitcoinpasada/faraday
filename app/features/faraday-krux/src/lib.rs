//! A step-flow feature of the app: Krux codes.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.

#![expect(dead_code, reason = "the fields are read once the bodies are written")]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod read;
mod rules;
mod msg;
mod present;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use read::{Landing, OpenFailure, Read, Stage};
pub use rules::{Code, IdChoice, Options, Problem, side, sizes, unhex, is_note_text, COUNT_ASKED, DEPTH_MAX};
pub use msg::{Msg, Out, Own, Press};
pub use state::{Krux, State};
pub use update::{Answer, Refusal, Step};

pub const JOBS: &[JobKind] = &[];
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "krux.KefTool",
    n: 0,
}];
