//! A feature of the app: the Starter's Appearance and About.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod build;
mod model;
mod msg;
mod page;
mod present;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct StarterAppearance;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Appearance page.
    Appearance,
    /// The About page.
    About,
}

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Where the Appearance page's scroll stands.
pub(crate) const APPEARANCE_SCROLL: Anchor = Anchor {
    scope: "starter_appearance.Appearance",
    n: 0,
};
/// Where About's scroll stands.
pub(crate) const ABOUT_SCROLL: Anchor = Anchor {
    scope: "starter_appearance.About",
    n: 1,
};
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[APPEARANCE_SCROLL, ABOUT_SCROLL];
