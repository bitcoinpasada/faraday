//! A shared owner (feature): the list and Create a vault.
//! Section 09 §4.4 and §4.5: the feature's shape, `impl shared::Owner` where it is a top state,
//! its `Press`; the vaults and the settings re-export the kernel's `Page`.

#![warn(missing_docs)]

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod cost;
mod dice;
mod form;
mod model;
mod msg;
mod name;
mod page;
mod present;
mod problem;
mod state;
mod steps;
mod strength;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use cost::{CUSTOM, LIGHT_MIB, PRESETS, SIZES, need_mib};
pub use form::{Card, CreateForm, Focus, KeyChoice, Step};
pub use model::Model;
pub use msg::{Made, Msg, Out, Press};
pub use name::{LABEL_MAX, NAME_MAX, free_vault_name, vault_stem};
pub use problem::Problem;
pub use state::State;
pub use strength::Strength;
pub use update::Refusal;

/// Practice's own passphrase, which the dice entry puts in place of rolled words there.
pub const PUBLIC_PASSPHRASE: &str = "faraday";

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct VaultList;

/// The Argon2id run that makes a vault, on the heavy lane.
pub const MAKE: JobKind = JobKind("vault-make");

/// The kinds of jobs the feature runs.
pub const JOBS: &[JobKind] = &[MAKE];
/// What the feature carries through a lock.
pub const CARRY: &[CarryName] = &[];
/// Where the page's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "vaults.Vaults",
    n: 1,
};
/// Where each page and sheet remembers its scroll.
pub const ANCHORS: &[Anchor] = &[];
