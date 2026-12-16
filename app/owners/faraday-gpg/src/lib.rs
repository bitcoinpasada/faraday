//! A shared owner (feature): GPG keys, paperkey restore, Make a key and a signature's code.
//! Section 09 §4.4 and §4.5: the feature's shape, `impl shared::Owner` where it is a top state,
//! its `Press`; the vaults and the settings re-export the kernel's `Page`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod code;
mod fault;
mod make;
mod model;
mod msg;
mod page;
mod present;
mod restore;
mod rules;
mod sheet;
mod sign;
mod state;
#[cfg(test)]
mod tests;
mod told;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use fault::Fault;
pub use model::Model;
pub use msg::{Msg, Out, Press, Which};
pub use present::{RESTORE_SHEET, sheet};
pub use rules::{DEFAULT_YEARS, SKEW, TEXT_MAX, Unusable, YEAR, small_text};
pub use state::State;
pub use update::{Refusal, waits_for_the_stick};

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Gpg;

/// The kinds of jobs the feature runs.
pub const JOBS: &[JobKind] = &[];
/// What the feature carries through a lock.
pub const CARRY: &[CarryName] = &[];
/// Where the page's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "gpg.Gpg",
    n: 1,
};
/// The hold that marks the key revoked.
pub(crate) const HOLD: Anchor = Anchor {
    scope: "gpg.Gpg",
    n: 2,
};
/// The hold that signs the ticked files.
pub(crate) const SIGN_HOLD: Anchor = Anchor {
    scope: "gpg.Gpg",
    n: 3,
};
/// Where each page and sheet remembers its scroll.
pub const ANCHORS: &[Anchor] = &[
    SCROLL,
    HOLD,
    SIGN_HOLD,
    present::RESTORE_SHEET,
    present::RESTORE_SCROLL,
];
