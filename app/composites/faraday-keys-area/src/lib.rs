//! The keys composite of the device app: New key, randomness, codex32 shares, Add a key, Krux codes, BIP-85, Convert, Vanity and Secure Boot keys.
//! Section 09 §4.6: the composite's shape (03 §6, 06 §4.2).
#![warn(missing_docs)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod asked;
mod model;
mod msg;
mod page;
mod present;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use asked::{Ask, Asker};
pub use model::{Body, Over};
pub use msg::{Msg, Out, Press};
pub use present::{anchor, body, over};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`.
pub struct Keys;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The key gen page.
    KeyGen,
    /// The randomness page.
    Randomness,
    /// The entry page.
    Entry,
    /// The kef tool page.
    KefTool,
    /// The bip85 page.
    Bip85,
    /// The convert page.
    Convert,
    /// The vanity page.
    Vanity,
}

/// The jobs the area starts: none.
pub const JOBS: &[JobKind] = &[];
/// What the area keeps across a lock: nothing.
pub const CARRY: &[CarryName] = &[];
/// The anchors the area declares: none.
pub const ANCHORS: &[Anchor] = &[];
