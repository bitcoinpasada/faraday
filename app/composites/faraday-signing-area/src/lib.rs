//! The signing composite of the device app: Spend, Decode with the nonce and signer checks, and messages.
//! Section 09 §4.6: the composite's shape (03 §6, 06 §4.2).
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod flows;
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

pub use flows::{offers_message, spends_from};
pub use model::{Body, Over};
pub use msg::{Msg, Out, Press};
pub use present::{body, over};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`.
pub struct Signing;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The spend page.
    Spend,
    /// The decode page.
    Decode,
    /// The nonce check page.
    NonceCheck,
    /// The signer check page.
    SignerCheck,
    /// The message page.
    Message,
    /// The check message page.
    CheckMessage,
}

/// The jobs the area starts: none.
pub const JOBS: &[JobKind] = &[];
/// What the area keeps across a lock: Spend's PSBT offered and the signed messages' files.
pub const CARRY: &[CarryName] = &[faraday_spend::CARRY[0], faraday_messages::CARRY[0]];
/// The anchors the area declares: none.
pub const ANCHORS: &[Anchor] = &[];
