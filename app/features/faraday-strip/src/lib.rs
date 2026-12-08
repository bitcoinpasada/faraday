//! A feature of the app: the strip and the Samples sheet.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod labels;
mod load;
mod model;
mod msg;
mod page;
mod present;
mod rows;
mod state;
mod sticks;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::{Hosted, Model};
pub use msg::{Msg, Out, Press};
pub use state::{Menu, Pick, State};
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Strip;

/// The job that reads the ticked sample wallets' descriptions.
pub(crate) const LOAD: JobKind = JobKind("strip.load");

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[LOAD];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[SAMPLES_SHEET];

/// Keys the Samples sheet's scroll.
pub(crate) const SAMPLES_SHEET: Anchor = Anchor {
    scope: "strip.Samples",
    n: 0,
};

#[cfg(test)]
mod marks_tests;
#[cfg(test)]
mod tests;
