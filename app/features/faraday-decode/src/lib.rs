//! A feature of the app: Decode a transaction, a step flow; the nonce and signer checks.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

#[cfg(feature = "crosscheck")]
pub mod crosscheck;
mod flow;
mod model;
mod msg;
mod nonce;
#[cfg(test)]
mod nonce_tests;
mod page;
mod present;
mod signer;
mod state;
#[cfg(test)]
mod tests;
mod tx;
mod typed;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use flow::{DecodeFlow, DecodeOwn, DecodeStep};
pub use model::{Model, NonceModel, SignerModel};
pub use msg::{DecodePress, Msg, NonceOf, Out, Press, SignerOf};
pub use nonce::{Checked, NonceFlow, NonceOwn, NoncePress, NonceStep};
pub use signer::{Chosen, SignerFlow, SignerOwn, SignerPress, SignerStep, Slot};
pub use state::State;
pub use tx::{Refused, Source};
pub use typed::{TYPED_MAX, Why};
pub use update::Said;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Decode;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The page that decodes a transaction.
    Decode,
    /// The page that checks a nonce.
    NonceCheck,
    /// The page that checks a signer.
    SignerCheck,
}

/// The feature runs no job.
pub const JOBS: &[JobKind] = &[];
/// The feature carries nothing across a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "decode.Decode",
        n: 0,
    },
    Anchor {
        scope: "decode.NonceCheck",
        n: 1,
    },
    Anchor {
        scope: "decode.SignerCheck",
        n: 2,
    },
];
