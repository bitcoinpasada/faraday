//! A feature of the app: codex32 shares: the worksheet in KeyGen and Entry.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

#[cfg(test)]
#[global_allocator]
static LEAK: faraday_leak_scan::Leak = faraday_leak_scan::Leak::new();

mod body;
mod cell_view;
pub mod correct;
pub mod correct_screen;
mod dice_view;
mod make;
mod model;
mod msg;
mod page;
mod present;
mod screen;
#[cfg(test)]
mod screen_tests;
mod state;
pub mod taken;
#[cfg(test)]
mod tests;
mod types;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use make::{Made, Make};
pub use model::Model;
pub use msg::{Locked, Msg, Out, Press};
pub use present::correction_words;
pub use state::{Leaves, State};
pub use types::*;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct CodexShares;

/// The background jobs this feature runs: none.
pub const JOBS: &[JobKind] = &[];
/// The names this feature carries across a lock: none.
pub const CARRY: &[CarryName] = &[];
/// The anchors the feature's sheet is drawn at.
pub const ANCHORS: &[Anchor] = &[
    body::SHEET,
    // The body's scroll, numbered by the round begun (`page::scroll`): a worksheet begun afresh
    // opens at its top.
    Anchor {
        scope: "codex_shares.Body",
        n: 0,
    },
    cell_view::CELL,
];
