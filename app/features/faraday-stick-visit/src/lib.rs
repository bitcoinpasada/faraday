//! A feature of the app: sticks coming and going: the visit in Files.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod arrive;
mod copy;
mod folders;
mod model;
mod msg;
mod names;
mod page;
mod pills;
mod present;
mod receipt;
mod same;
mod same_ask;
mod sheets;
mod state;
mod ticks;
mod update;
mod wait;
mod words;
mod write;

#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod tests;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use arrive::{identity, is_settings};
pub use folders::{BOOT_FOLDER, FIRST_BACKUP, backup_folder, folder_number};
pub use model::Model;
pub use msg::{Kept, Msg, Out, Press, Wrote};
pub use names::free_name;
pub use pills::{MAX_STICK_PILLS, Pill, PillsFor, Wanted, pills, pressed};
pub use same::{Mark, SameFiles};
pub use state::{
    Answer, Ask, Logged, NameTaken, Origin, Receipt, Receipted, Send, Sending, Sent, Sheet, State,
    Taken, Then, Unprotected, Why,
};
pub use update::Refusal;
pub use wait::{WRITE_WAITING, WriteWait};
pub use words::in_the_way;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct StickVisit;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// What a lock carries: a "Lock and write", by names and hashes.
pub const CARRY: &[CarryName] = &[WRITE_WAITING];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "stick_visit.Taken",
        n: 0,
    },
    Anchor {
        scope: "stick_visit.NameTaken",
        n: 1,
    },
    Anchor {
        scope: "stick_visit.WriteOut",
        n: 2,
    },
    Anchor {
        scope: "stick_visit.Pull",
        n: 3,
    },
];
