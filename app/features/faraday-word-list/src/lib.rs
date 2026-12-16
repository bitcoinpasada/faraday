//! A feature of the app: the word lists. BIP-39's English list and the three EFF diceware lists,
//! each word with its number and what names it (its bits, or the dice that roll it), on a sheet
//! over the page it was opened from, so that a word a key or a passphrase is made of can be found
//! in its list and checked by hand.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod lists;
mod model;
mod msg;
mod page;
mod present;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use lists::{LISTS, List, eff_place};
pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use state::State;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct WordList;

/// The feature runs no job.
pub const JOBS: &[JobKind] = &[];
/// The feature carries nothing across a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "word_list.Sheet",
        n: 0,
    },
    SCROLL,
    TARGET,
];

/// Keys the rows' scroll, which a search or a new list sends back to the top.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "word_list.Scroll",
    n: 1,
};

/// The marked word's place among the rows, registered while drawing: the follow flag brings it
/// into view.
pub(crate) const TARGET: Anchor = Anchor {
    scope: "word_list.Target",
    n: 2,
};
