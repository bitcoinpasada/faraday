//! A feature of the app: the Starter's Home (`docs/STARTER.md` §3.1, §3.1a).
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod build;
pub mod checks;
mod model;
mod msg;
mod page;
mod present;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Item, Msg, Out, Press, RestartTo};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct StarterHome;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];

/// Where the page's scroll stands, keyed in the motion store beside the page's own anchor.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "starter_home.Home",
    n: 1,
};

/// Where the right-hand pane's scroll stands on the wide layout.
pub(crate) const TILE_SCROLL: Anchor = Anchor {
    scope: "starter_home.Home",
    n: 2,
};

/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "starter_home.Home",
        n: 0,
    },
    TILE_SCROLL,
    SCROLL,
];
