//! A step-flow feature of the app: silent payments.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod account;
mod check;
mod model;
mod msg;
mod out;
mod payment;
mod present;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use check::{RecordCheck, record_check};
pub use model::Model;
pub use msg::{Msg, Out, Own, Press, Toast};
pub use payment::{Checked, Paid, Verdict};
pub use state::{DnsField, RecordFile, Silent, State};
pub use update::{Answer, Refusal, Step};

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "silent.Silent",
        n: 0,
    },
    account::SCROLL,
];

#[cfg(test)]
mod tests;
#[cfg(test)]
mod vectors;
