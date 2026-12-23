//! A feature of the app: Add randomness and the rollers.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod dice;
mod die;
mod model;
mod msg;
mod own;
mod page;
mod present;
#[cfg(test)]
mod roll_tests;
mod screen;
#[cfg(test)]
mod screen_tests;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use dice::{DiceEntry, Part, Used, dice_aim, dice_word_indices, dice_words};
pub use die::{ROW_H, die_alone, five_dice};
pub use faraday_dice::{
    Act, FiveAct, FiveRoller, Pad, PerClick, REACHES, Reach, Roller, STRONG_BITS, Sim, Where,
};
pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use screen::{Ask, blocks as dice_entry_blocks, rolls_keys};
pub use state::{Offers, State};
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Randomness;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "randomness.Randomness",
        n: 0,
    },
    SCROLL,
];
/// Where the page's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "randomness.Randomness",
    n: 1,
};
