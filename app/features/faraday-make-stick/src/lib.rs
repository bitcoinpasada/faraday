//! A step-flow feature of the app: the Starter's Make a Faraday stick and Make a Pi card
//! (STARTER §3.2, §3.3, §4). It lists the disks the operating-system adapter reports, offers only
//! a removable one the person chooses, and asks the adapter to write the image chosen to that
//! disk alone once Confirm's Write is pressed; the writing, the reading back and every disk call
//! are the adapter's (`WriteStick`, 02 §8).
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod boot_check;
pub mod found;
mod model;
mod msg;
pub mod pick;
mod present;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use pick::Making;
pub use state::{Boot, MakeStick, State, Write};
pub use update::{Answer, Card, Refusal, Step};

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The make-stick flow.
    Make,
}

/// The kernel jobs this feature starts: none.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock: none.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "make_stick.Make",
    n: 0,
}];
