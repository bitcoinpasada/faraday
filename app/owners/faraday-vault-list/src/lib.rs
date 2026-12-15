//! A shared owner (feature): the list and Make a new vault, a step flow.
//! Section 09 §4.4 and §4.5: the feature's shape, `impl shared::Owner` where it is a top state,
//! its `Press`; the vaults and the settings re-export the kernel's `Page`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod cost;
mod dice;
mod flow;
mod form;
mod key_sheet;
mod marks;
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
pub use flow::{Answer, CreateRefusal};
pub use form::{Card, CreateForm, Focus, KeyChoice, Step};
pub use key_sheet::{KEY_SHEET, sheet};
pub use dice::Rolling;
pub use marks::{Marks, VaultMark};
pub use model::Model;
pub use msg::{CreatePress, Made, Msg, Out, Own, Press};
pub use name::{LABEL_MAX, NAME_MAX, free_vault_name, vault_stem};
pub use problem::Problem;
pub use state::{NewVault, State};
pub use strength::Strength;
pub use update::{Refusal, waits_for_the_stick};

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
    scope: "vault_list.Vaults",
    n: 1,
};
/// Where the tile's scroll stands beside the session pane on the wide layout.
pub(crate) const TILE_SCROLL: Anchor = Anchor {
    scope: "vault_list.Vaults",
    n: 3,
};
/// The hold that makes a vault with a key file drawn for it.
pub const CREATE_HOLD: Anchor = Anchor {
    scope: "vaults.CreateHold",
    n: 2,
};
/// The anchors the feature declares: the create hold; the page's scroll is keyed beside the page.
pub const ANCHORS: &[Anchor] = &[
    CREATE_HOLD,
    SCROLL,
    TILE_SCROLL,
    KEY_SHEET,
    key_sheet::SCROLL,
];
