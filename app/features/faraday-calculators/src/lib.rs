//! A feature of the app: the calculators.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
mod state;
mod units;
mod update;
mod work;
#[cfg(test)]
mod tests;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::{Choice, Line, Model, Typing, Words};
pub use msg::{Msg, Out, Press};
pub use state::{
    Card, FILL_MAX, Head, MAX_AMOUNTS, MAX_SATS, Note, Read, Script, State, TYPED_MAX, Tool, Word,
};
pub use update::{Refusal, Said};

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Calculators;

pub const JOBS: &[JobKind] = &[];
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "calculators.Tools",
    n: 0,
}];
