//! A feature of the app: signing and checking messages.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
//!
//! Two step flows in one feature: Sign a message (`sign`) and Check a signed message (`check`).
//! Sign a message runs every refusal that comes before the key, then asks the session owner to
//! sign (a feature builds no signing job, rule A35), takes only the answer of the live ask, and
//! shows a signature only once it verifies for the receive address asked for and the message
//! written. Check a signed message parses a text, judges its signature and looks for its address
//! among the loaded wallets. Both draw the signed text with its hidden characters marked.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod check;
mod model;
mod msg;
mod page;
mod present;
mod sign;
mod state;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_screens;
#[cfg(test)]
mod tests_sign;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use check::{
    CheckFlow, CheckOwn, CheckRefusal, CheckStep, Found, Outcome, Report, Source, Verdict, Why,
};
pub use model::Model;
pub use msg::{CheckPress, Msg, Out, Press, SignPress};
pub use sign::{Format, SignAnswer, SignFlow, SignOwn, SignRefusal, SignStep};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Messages;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The sign-a-message flow.
    Message,
    /// The check-a-message flow.
    CheckMessage,
}

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock: the signed messages' files and their keys.
pub const CARRY: &[CarryName] = &[sign::SIGNED_FILES];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "messages.Message",
        n: 0,
    },
    Anchor {
        scope: "messages.CheckMessage",
        n: 1,
    },
];
