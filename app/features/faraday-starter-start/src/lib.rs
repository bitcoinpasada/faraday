//! A feature of the app: the Starter's start.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod bitlocker;
mod boot_menu;
pub mod hold;
mod key_sheet;
mod model;
mod msg;
mod notes;
mod page;
mod phone;
mod present;
mod state;
mod update;
mod words;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::{Model, SheetModel};
pub use msg::{Msg, Out, Press, RestartTo};
pub use present::{let_through_sheet, sheet};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct StarterStart;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
/// The Start page's scroll.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "starter_start.Start",
    n: 0,
};
/// The Restart sheet's scroll.
pub(crate) const RESTART: Anchor = Anchor {
    scope: "starter_start.Restart",
    n: 0,
};
/// The Let through sheet's scroll.
pub(crate) const LET_THROUGH: Anchor = Anchor {
    scope: "starter_start.LetThrough",
    n: 0,
};
/// The Let through sheet's Hold to continue.
pub(crate) const HOLD_LET_THROUGH: Anchor = Anchor {
    scope: "starter_start.HoldLetThrough",
    n: 1,
};
/// The Restart sheet's Hold to restart, shown where BitLocker may ask for its key.
pub(crate) const HOLD_RESTART: Anchor = Anchor {
    scope: "starter_start.HoldRestart",
    n: 2,
};
/// Each page and sheet (06 §4.2): the page's, the Restart sheet's, the Let through sheet's, then
/// the two holds.
pub const ANCHORS: &[Anchor] = &[SCROLL, RESTART, LET_THROUGH, HOLD_LET_THROUGH, HOLD_RESTART];
