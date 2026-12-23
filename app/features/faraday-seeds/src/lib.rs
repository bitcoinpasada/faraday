//! A feature of the app: a seed read, and Sweep.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
//!
//! The seed passphrase sheet (`read`) asks how a seed read loads; the Sweep sheet (`sweep`) sweeps the coins of one
//! private key. A typed passphrase is held and filtered only by `faraday-pass-field`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
mod read;
mod state;
mod sweep;
mod update;
mod words;

#[cfg(test)]
mod tests;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Added, Chosen, Msg, Out, Passphrased, Press, Scanned, Step};
pub use read::{
    ForSpendBackup, Opening, Problem as ReadProblem, Read, ReadAs, Sheet as ReadSheet, Source,
};
pub use state::{State, Taken, Timing};
pub use sweep::{
    OutputLine, Problem as SweepProblem, Review, Sheet as SweepSheet, Signed, Stop, Sweep, Warn,
};
pub use update::{Refusal, takes_card};

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Seeds;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[update::WORK];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "seeds.SeedRead",
        n: 0,
    },
    Anchor {
        scope: "seeds.Sweep",
        n: 1,
    },
    present::SCROLL,
    present::HOLD,
];
