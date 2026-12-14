//! A feature of the app: delete and zeroing.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
mod rules;
mod state;
mod update;

#[cfg(test)]
mod tests;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Kind, Msg, Out, Press, Pulled, Said, What, Why};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Zeroing;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "zeroing.Delete",
        n: 0,
    },
    Anchor {
        scope: "zeroing.Zeroing",
        n: 1,
    },
    HOLD,
    Anchor {
        scope: "zeroing.Scroll",
        n: 0,
    },
    Anchor {
        scope: "zeroing.Scroll",
        n: 1,
    },
];

/// Where a sheet's scroll stands, keyed beside the sheet's own anchor.
pub(crate) fn scroll(n: u32) -> Anchor {
    ANCHORS[SCROLLS_AT + n as usize]
}

/// Where the sheets' scrolls start in `ANCHORS`.
const SCROLLS_AT: usize = 3;

/// The Delete sheet's hold.
pub(crate) const HOLD: Anchor = Anchor {
    scope: "zeroing.Hold",
    n: 2,
};
