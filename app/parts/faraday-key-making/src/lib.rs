//! An application part: making a key: its entries, the words made, the quiz (03 §9.3).
//! Section 09 §4.3: `State` (fields private), `Msg`, `Press`, `update`, a `Read<'s>` view for its
//! owner's `present`, and `AtLock` for `State`.
//!
//! Shared by New key and Make a new wallet's Keys card. The entries (dice, coins, cards, hex
//! digits, this device's generator), the words they make, the passphrase pair and the quiz are
//! here; the flow around them, and the session's answers, are the owner's. Every secret held
//! here wipes on drop, is never printed and never copied except into the wiping type that goes
//! to the session.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod check;
mod die;
#[cfg(test)]
mod die_tests;
mod gate;
mod quiz;
mod read;
mod shares;
mod state;
#[cfg(test)]
mod tests;
mod update;
mod way;
mod working;

pub use check::{Caution, Counts};
pub use faraday_dice::{Act, PerClick, Roller, Sim};
pub use faraday_entropy::Source;
pub use gate::{LockRefusal, add_key, lock_refusal};
pub use quiz::{CHOICES, Quiz, QuizState, WordList};
pub use read::Read;
pub use shares::{MOST_SHARES, SHARE_COUNTS};
pub use state::{CARD_COUNTS, COUNTS, Finished, Note, State};
pub use update::{Msg, Press, ask_order, deal, press_of_key, tick, update};
pub use way::{Group, MEMBERS, WAYS, Way};
pub use working::{Cell, WordWork, Working};
