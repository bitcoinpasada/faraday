//! A shared owner (feature): inside a vault, KeePass export.
//! Section 09 §4.4 and §4.5: the feature's shape, `impl shared::Owner` where it is a top state,
//! its `Press`; the vaults and the settings re-export the kernel's `Page`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod code_row;
#[cfg(test)]
mod code_tests;
mod copy;
mod edit;
mod editing;
mod export;
mod form;
mod form_page;
mod key_file;
mod kinds;
mod load;
mod loading;
mod model;
mod msg;
mod page;
mod present;
mod rekey;
mod said;
mod saving;
mod seals;
mod seedqr;
mod sheets;
mod state;
mod stick;
#[cfg(test)]
mod tests;
mod unread;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use code_row::Codes;
pub use copy::{Cannot, Locked, item_waits};
pub use edit::{Done as EditDone, Edit, Refused as EditRefused, apply, room_after};
pub use export::{EXPORT, EXPORT_CHECK, ExportMade};
pub use key_file::{KeyApplied, KeyEdit, KeyRefused, apply_key_file};
pub use model::Model;
pub use msg::{Msg, Out, Press, Secret};
pub use present::{shown_vault_name, way_back};
pub use rekey::{Refused as RekeyRefused, Rekey, Rekeyed};
pub use said::{KeyWhy, Said, Why};
pub use saving::KeySave;
pub use sheets::{
    COPY_SHEET, DELETE_HOLD, KEEP_SHEET, KEY_HOLD, KEY_SHEET, LOAD_SHEET, PASS_SHEET, REKEY_SHEET,
    SAVE_ALSO_SHEET, SAVE_HOLD, SAVE_SHEET, TRIM_SHEET, sheet,
};
pub use state::{Place, Secrets, State};
pub use update::{Refusal, waits_for_the_stick};

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct VaultContents;

/// The job that works a load's keys out over the open vault.
pub const LOAD: JobKind = JobKind("vault-contents.load");
/// The job that makes a slow kind of a wallet's files for Save to a stick (a multisig config,
/// whose making rebuilds the wallet to check it).
pub const STICK_FILES: JobKind = JobKind("vault-contents.stick-files");
/// The kinds of jobs the feature runs.
pub const JOBS: &[JobKind] = &[LOAD, EXPORT, EXPORT_CHECK, STICK_FILES];
/// What the feature carries through a lock.
pub const CARRY: &[CarryName] = &[];
/// Where the contents page's scroll stands, beside the page's own anchor.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "vault_contents.Contents",
    n: 1,
};
/// Where a record's own page stands, apart from its list's, which keeps its place under it.
pub(crate) const ITEM_SCROLL: Anchor = Anchor {
    scope: "vault_contents.Contents",
    n: 2,
};
/// Where each page and sheet remembers its scroll.
pub const ANCHORS: &[Anchor] = &[
    LOAD_SHEET,
    PASS_SHEET,
    TRIM_SHEET,
    DELETE_HOLD,
    COPY_SHEET,
    SAVE_ALSO_SHEET,
    KEEP_SHEET,
    SAVE_SHEET,
    SAVE_HOLD,
    KEY_HOLD,
    KEY_SHEET,
    REKEY_SHEET,
    SCROLL,
    ITEM_SCROLL,
    sheets::SCROLL,
];
