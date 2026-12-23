//! A feature of the app: sticks coming and going: the visit in Files.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod arrive;
mod copy;
mod file_menu;
mod folders;
mod kept;
mod left;
mod model;
mod msg;
mod names;
mod on_stick;
mod pills;
mod present;
mod receipt;
mod same;
mod same_ask;
mod sheets;
mod state;
mod stick_name;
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

pub use arrive::{SETTINGS_FILE, identity, is_settings};
pub use folders::{BOOT_FOLDER, FIRST_BACKUP, backup_folder, folder_number};
pub use kept::{LOOKED, Looked};
pub use model::Model;
pub use msg::{Kept, Msg, Out, Press, Putting, Wrote};
pub use names::{NameRefusal, checked, free_name, split};
pub use pills::{MAX_STICK_PILLS, Pill, PillsFor, Wanted, pills, pressed};
pub use present::on_the_stick;
pub use state::{
    Answer, Ask, Logged, NameTaken, Origin, Receipt, Receipted, Send, Sending, Sent, Sheet, State,
    Taken, Then, Unprotected, Why,
};
pub use update::Refusal;
pub use kept::{RECEIPT, RENAMED};
pub use wait::{WRITE_WAITING, WriteWait};
pub use words::in_the_way;

/// The feature: `Feature` and `Present`. It has no page of its own: its two cards stand on the
/// Files page ([`Model::into_cards`]) and its sheets over it ([`sheet`]).
pub struct StickVisit;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// What a lock carries: a "Lock and write", by names and hashes; that the boot stick was looked at;
/// the last write's receipt; and the names the person gave files For the stick.
pub const CARRY: &[CarryName] = &[WRITE_WAITING, LOOKED, RECEIPT, RENAMED];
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
    Anchor {
        scope: "stick_visit.File",
        n: 4,
    },
    Anchor {
        scope: "stick_visit.Rename",
        n: 5,
    },
    Anchor {
        scope: "stick_visit.Details",
        n: 6,
    },
    Anchor {
        scope: "stick_visit.StickName",
        n: 7,
    },
    Anchor {
        scope: "stick_visit.TextSeed",
        n: 8,
    },
    sheets::HOLD_OVERWRITE,
    // A scroll for each sheet, numbered from 5 up by the sheet's own number (`sheets::scroll`).
    Anchor {
        scope: "stick_visit.Scroll",
        n: 5,
    },
];

/// The sheet on show, with its anchor: none when none is. The Files page draws it through the
/// sheet template, in its own press.
#[must_use]
pub fn sheet<'s>(
    state: &'s State,
    view: &faraday_kernel::View<'_>,
    show: &faraday_kernel::Show<'_>,
) -> Option<(Anchor, faraday_organisms::sheet::DialogModel<'s, Press>)> {
    sheets::sheet(state, view, show)
}
