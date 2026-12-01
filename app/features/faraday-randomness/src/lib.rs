//! A feature of the app: Add randomness and the rollers.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod dice;
mod die;
mod five;
mod model;
mod msg;
mod own;
mod page;
mod present;
#[cfg(test)]
mod roll_tests;
mod roller;
mod screen;
#[cfg(test)]
mod screen_tests;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use dice::{DiceEntry, Pad, Part, STRONG_BITS, Used, dice_aim, dice_word_indices, dice_words};
pub use die::{ROW_H, die_alone, five_dice};
pub use five::{Act as FiveAct, FiveRoller, REACHES, Reach, Where};
pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use roller::{Act, PerClick, Roller, Sim};
pub use screen::{Ask, blocks as dice_entry_blocks};
pub use state::{Offers, State};
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Randomness;

pub const JOBS: &[JobKind] = &[];
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "randomness.Randomness",
    n: 0,
}];
