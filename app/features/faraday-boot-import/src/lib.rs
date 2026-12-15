//! A feature of the app: the boot import: the list tile, the Import and TextSeed sheets.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod kept;
mod kind;
mod model;
mod msg;
mod page;
mod present;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use kept::{LOOKED, Looked};
pub use model::{Model, Step};
pub use msg::{Brought, Declined, Found, Msg, Out, Press, Reading, Short, Unlock};
pub use present::short_words;
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct BootImport;

/// The background jobs this feature runs: none.
pub const JOBS: &[JobKind] = &[];
/// The names this feature carries across a lock: that the boot stick was looked at.
pub const CARRY: &[CarryName] = &[LOOKED];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "boot_import.Import",
        n: 0,
    },
    Anchor {
        scope: "boot_import.TextSeed",
        n: 1,
    },
];
