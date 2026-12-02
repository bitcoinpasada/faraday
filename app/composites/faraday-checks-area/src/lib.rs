//! The checks composite of the device app: the Check page and the seed checks.
//! Section 09 §4.6: the composite's shape (03 §6, 06 §4.2).
#![warn(missing_docs)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
mod rows;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use model::{Body, Model, Over};
pub use msg::{Msg, Out, Press};
pub use present::{body, over};
pub use rows::Backup;
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`.
pub struct Checks;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Check page.
    Check,
    /// The seed checks' page for checking my own seed.
    SeedCheck,
    /// The seed checks' page for checking a multisig setup.
    MultisigCheck,
}

/// The jobs the composite starts: none.
pub const JOBS: &[JobKind] = &[];
/// The values the composite carries over a lock: none.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2): the Check page's scroll, the backup menu's and the right-hand
/// pane's own.
pub const ANCHORS: &[Anchor] = &[SCROLL, BACKUPS, TILE_SCROLL];

/// Where the right-hand pane's scroll stands on the wide layout, where the pane is as tall as the
/// window and holds more than it shows.
pub(crate) const TILE_SCROLL: Anchor = Anchor {
    scope: "checks.Check",
    n: 2,
};

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "checks.Check",
    n: 0,
};
pub(crate) const BACKUPS: Anchor = Anchor {
    scope: "checks.Backups",
    n: 1,
};
