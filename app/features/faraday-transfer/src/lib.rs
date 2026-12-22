//! A feature of the online app: Transfer: Send, the Downloads folder's files as codes; Send text;
//! and Receive, the camera's codes saved as files in Downloads
//! (`main`'s `faraday-core` transfer module; `docs/migration/inventory/features/transfer.md`).
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
mod send;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Transfer;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[SCROLL];

/// Keys the page's scroll.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "transfer.Transfer",
    n: 0,
};
