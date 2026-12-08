//! A feature of the app: the Starter's install.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
pub mod reason;
pub mod state;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Install;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Install page.
    Install,
}

/// The feature runs no job.
pub const JOBS: &[JobKind] = &[];
/// The feature carries nothing across a lock.
pub const CARRY: &[CarryName] = &[];
/// Where the page's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "install.Install",
    n: 0,
};
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[SCROLL];
