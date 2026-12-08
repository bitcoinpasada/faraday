//! A feature of the app: the Starter's guide.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct StarterGuide;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Where the page's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "starter_guide.Guide",
    n: 0,
};
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[SCROLL];

/// The Starter's guide pages, in the guide's order (`docs/guide/starter-*.md`).
pub const PLACES: &[&str] = &[
    "starter-home",
    "starter-make",
    "starter-stick",
    "starter-start",
    "starter-tools",
    "starter-templates",
    "starter-install",
    "starter-appearance",
];
