//! A feature of the app: signing and checking messages.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
//!
//! Two step flows in one feature: Sign a message (`sign`) and Check a signed message (`check`).
//! The signing itself is not built: the session owner has no change that signs a message, and a
//! feature never builds a signing job or a view of the session's keys (rule A35), so Sign a
//! message ends at the refusal that says so, after every rule that comes before the key.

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
    CheckFlow, CheckOwn, CheckRefusal, CheckStep, Found, Outcome, Report, Verdict, Why,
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
    Message,
    CheckMessage,
}

pub const JOBS: &[JobKind] = &[];
pub const CARRY: &[CarryName] = &[];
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
