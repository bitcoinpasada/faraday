//! A step-flow feature of the app: the calculators, each an Input and a Result, Units one card.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step` (`Card`).
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod present;
mod state;
#[cfg(test)]
mod tests;
mod units;
mod update;
mod work;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use state::{
    Calculators, Card, FILL_MAX, Head, MAX_AMOUNTS, MAX_SATS, Note, Read, Script, Source, State,
    TYPED_MAX, Tool, Word,
};
pub use update::{Refusal, Said};

/// The background jobs this feature runs: none.
pub const JOBS: &[JobKind] = &[];
/// The names this feature carries across a lock: none.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "calculators.Tools",
    n: 0,
}];
