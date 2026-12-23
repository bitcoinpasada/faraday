//! A feature of the app: Add a key.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod add;
mod check;
#[cfg(test)]
mod correct_tests;
mod electrum;
mod model;
#[cfg(test)]
mod more_tests;
mod msg;
mod page;
mod present;
mod sample;
mod state;
#[cfg(test)]
mod tests;
mod update;
mod vault;
mod wanted;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Added, Msg, Out, Press};
pub use present::Said;
pub use state::{Back, Begin, More, NoRoom, State};
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct AddKey;

/// The jobs this feature runs.
pub const JOBS: &[JobKind] = &[];
/// The values this feature carries across a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
/// Where the page's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "add_key.Entry",
    n: 1,
};

/// The view of the worksheet of a string checked, which keeps where it was panned to.
pub(crate) const CHECKED: Anchor = Anchor {
    scope: "add_key.Entry",
    n: 2,
};

/// The anchors of this feature's scopes.
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "add_key.Entry",
        n: 0,
    },
    SCROLL,
    CHECKED,
];
