//! A feature of the app: Explore, and Check an address, a step flow of its own (`Check`).
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod accounts;
mod check;
mod drawn;
mod explore;
mod list;
mod look;
mod model;
mod msg;
mod path;
mod present;
mod read;
mod state;
mod update;
mod ways;

#[cfg(test)]
mod tests;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use check::present::CheckModel;
pub use check::update::CheckRefusal;
pub use check::{Check, CheckMsg, CheckOwn, CheckPress, CheckState, CheckStep, Source};
pub use explore::{Explore, ExploreModel, ExplorePress, Eye, Match, PRESETS, Step, Tab};
pub use list::{Listed, Outcome, Row};
pub use look::{CHUNK, Found, LOOK, Look, Script, Stepped};
pub use msg::{Msg, Out, Press};
pub use path::{DEPTHS, PathError, account_of, implied_script, parse_path, stepped};
pub use read::{Secret, Unread, address_read, pasted_secret};
pub use state::State;
pub use update::Refusal;
pub use update::Said;
pub use ways::Way;

/// The feature: Explore's `Feature`; its pages are drawn by `present_explore` and `draw_explore`.
pub struct Addresses;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// Explore: the loaded key's accounts, path and addresses.
    Explore,
    /// Check an address: whether an address is the device's own.
    CheckAddress,
}

/// The most characters the field takes: more than any address or payment link is read at.
pub const FIELD_MAX: usize = 400;

/// The largest file read for addresses, bytes.
pub const FILE_MAX: usize = 64 * 1024;

/// Why text was not checked, under the field in the error colour (`main`'s refusal line).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Why {
    /// The clipboard had nothing, or the text was only white space.
    PastedNothing,
    /// The text is a secret: it was refused and the field emptied.
    Secret(Secret),
    /// An address-like text that is refused.
    Unread(Unread),
    /// The text is no address.
    NotBitcoin,
    /// The file is empty, over [`FILE_MAX`], or not UTF-8 text.
    NotText,
    /// The file is a wallet's descriptor.
    Descriptor,
    /// The file holds no address.
    NoneInFile,
    /// Explore's search takes letters and digits, at most 90: this paste is not an address to look for.
    NotSearchable,
    /// The session did not make the wallet of the find's account.
    NotMade,
}

/// The jobs this feature runs.
pub const JOBS: &[JobKind] = &[LOOK, explore::find::FIND];
/// The values this feature carries across a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "addresses.Explore",
        n: 0,
    },
    Anchor {
        scope: "addresses.CheckAddress",
        n: 1,
    },
    explore::SCROLL,
    explore::TILE_SCROLL,
];
