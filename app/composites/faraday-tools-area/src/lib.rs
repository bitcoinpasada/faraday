//! The tools composite of the device app: the Tools catalog, calculators, Lightning, invoices and the OTS check.
//! Section 09 §4.6: the composite's shape (03 §6, 06 §4.2).
#![warn(missing_docs)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod asked;
mod catalog;
mod model;
mod msg;
mod needs;
mod page;
mod present;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use asked::{Ask, Asker};
pub use catalog::{Def, TILES, found, groups, matches, tile};
pub use model::{Body, Model, Over};
pub use msg::{Msg, Out, Press};
pub use present::{body, over};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`.
pub struct Tools;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// Opens a tool of the catalog.
    Catalog,
    /// The tools page.
    Tools,
    /// The lightning page.
    Lightning,
    /// The invoice page.
    Invoice,
    /// The ots check page.
    OtsCheck,
}

/// The jobs the area starts: none.
pub const JOBS: &[JobKind] = &[];
/// What the area keeps across a lock: nothing.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2): the catalog's scroll and the right-hand pane's own.
pub const ANCHORS: &[Anchor] = &[SCROLL, TILE_SCROLL];

/// Where the right-hand pane's scroll stands on the wide layout, where the pane is as tall as the
/// window and holds more than it shows.
pub(crate) const TILE_SCROLL: Anchor = Anchor {
    scope: "tools.Catalog",
    n: 1,
};

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "tools.Catalog",
    n: 0,
};
