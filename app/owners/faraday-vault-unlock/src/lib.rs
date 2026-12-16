//! A shared owner (feature): Unlock a vault with its passphrase or key file (Job::heavy).
//! Section 09 §4.4 and §4.5: the feature's shape, `impl shared::Owner` where it is a top state,
//! its `Press`; the vaults and the settings re-export the kernel's `Page`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod need;
mod page;
mod present;
mod problem;
mod sheet;
mod state;
#[cfg(test)]
mod tests;
mod update;
mod words;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Import, Msg, Open, Opened, Out, Press};
pub use need::{APP_MIB, LIGHT_MIB, Need, need_mib, step_refusal};
pub use problem::Problem;
pub use sheet::{OLDER_SHEET, sheet};
pub use state::{KeyFile, MadeParts, Older, Pick, Stage, State};
pub use update::{Refusal, waits_for_the_stick};
pub use words::problem_line;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct VaultUnlock;

/// The Argon2id run that opens a vault, on the heavy lane.
pub const UNLOCK: JobKind = JobKind("vault-unlock.stretch");

/// The kinds of jobs the feature runs.
pub const JOBS: &[JobKind] = &[UNLOCK];
/// What the feature carries through a lock.
pub const CARRY: &[CarryName] = &[];
/// Where each page and sheet remembers its scroll.
pub const ANCHORS: &[Anchor] = &[SCROLL, OLDER_SHEET, sheet::SCROLL];
/// Where the page's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "vault_unlock.Unlock",
    n: 1,
};
