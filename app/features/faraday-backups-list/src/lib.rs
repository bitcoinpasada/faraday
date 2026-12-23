//! A feature of the app: Backups.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
//!
//! The list of every wallet's backups: each wallet's places, what each holds, what this device saw
//! of it, and the records a lock keeps. The composite reads the
//! open vaults for it; a backup writes no record yet (the spec's Open line).
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod area;
mod dated;
mod entries;
mod facts;
mod gather;
mod kept;
mod lines;
mod model;
mod msg;
mod page;
mod present;
mod reads;
mod record;
mod state;
#[cfg(test)]
mod tests;
mod update;
mod vault_state;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use area::{Area, Held, Marks, Synced};
pub use dated::{Check, KeptPlan, copy_takes, fits, notes_after};
pub use entries::{Entry, Known, counts, entries};
pub use facts::{Age, Facts, OpenVault, Receipt, Summary, VaultFile, Vaults, Waiting, ages};
pub use gather::Visit;
pub use kept::{KEPT, Kept, decode, encode};
pub use lines::{Line, Tone, backup_line_from, no_plan_kept_lines, record_lines};
pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use present::page;
pub use reads::Read;
pub use record::{CopyRead, Dated, KefMark, Record, Spot, place_line};
pub use state::State;
pub use vault_state::{summary_fits, summary_has_seed, vault_state};

/// Which of the ways in this page offers have their child built: a way in whose child is not
/// built is drawn dimmed and takes no press (a page that is not built has nothing to show).
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Ways {
    /// Whether the way in to make a backup is built.
    pub make: bool,
    /// Whether the way in to restore a backup is built.
    pub restore: bool,
}

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct BackupsList;

/// The jobs this feature runs.
pub const JOBS: &[JobKind] = &[];
/// The values this feature carries across a lock.
pub const CARRY: &[CarryName] = &[KEPT];
/// Where the page's scroll stands on a small panel.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "backups_list.Scroll",
    n: 0,
};
/// Where the card in the menu pane scrolls where it is taller than the pair.
pub(crate) const TILE_SCROLL: Anchor = Anchor {
    scope: "backups_list.Scroll",
    n: 1,
};
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "backups_list.Backups",
        n: 0,
    },
    SCROLL,
    TILE_SCROLL,
];
