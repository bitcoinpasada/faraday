//! A shared owner (composite): the open vaults and the vault features; impl vaults::Read.
//! Section 09 §4.4 and §4.5: the feature's shape, `impl shared::Owner` where it is a top state,
//! its `Press`; the vaults and the settings re-export the kernel's `Page`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod add_file;
mod backup_save;
#[cfg(test)]
mod codes_tests;
mod contents;
#[cfg(test)]
mod copies_tests;
mod files_kept;
mod flow_create;
mod flow_unlock;
mod gpg;
#[cfg(test)]
mod gpg_tests;
mod hand_tick;
mod history;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod import_unlock_tests;
mod keys_read;
mod labels;
mod let_go;
mod model;
mod msg;
mod on_stick;
mod page;
mod pending;
mod present;
mod put_every;
mod rekey;
mod room;
mod save;
#[cfg(test)]
mod save_tests;
mod sealed;
mod seals;
mod setup;
mod shown;
mod signed;
#[cfg(test)]
mod signed_tests;
mod state;
mod stick;
mod summaries;
#[cfg(test)]
mod tests;
mod ticks;
#[cfg(test)]
mod ticks_tests;
mod update;
mod wallet_copy;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use faraday_vault_contents::Press as ContentsPress;
pub use faraday_vault_list::Press as ListPress;
pub use model::{Model, SheetModel};
pub use msg::{Msg, Out, Press};
pub use present::{flows_in_progress, on_list, seeds_asked, sheets, way_back};
pub use shown::to_the_frame;
pub use state::{Asker, Gates, Open, OpenVault, State};
pub use summaries::{SUMMARIES, Summaries, Summary, hex_id};
pub use update::{dice_typed, lock_one};

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Vaults;

/// Its pages: the kernel's, so the online app names them (06 §4.2).
pub use faraday_kernel::vaults::Page;

/// The scroll anchor of the page `model` shows: the motion store's scope and the page turn's.
#[must_use]
pub fn anchor(model: &Model<'_>) -> Anchor {
    ANCHORS[match model {
        Model::List(_) => 0,
        Model::Unlock(_) => 1,
        Model::Contents(_) => 2,
        Model::Codes(_) => 3,
        Model::Gpg(_) => 4,
    }]
}

/// The kinds of jobs the feature runs.
pub const JOBS: &[JobKind] = &[keys_read::KEYS_READ];
/// What the feature carries through a lock.
pub const CARRY: &[CarryName] = &[
    faraday_vault_seal::SEALED,
    faraday_vault_seal::amounts::WAITING,
    pending::MARKED,
    summaries::SUMMARIES,
    on_stick::ON_STICK,
];
/// Where each page and sheet remembers its scroll.
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "vaults.Vaults",
        n: 0,
    },
    Anchor {
        scope: "vaults.Unlock",
        n: 0,
    },
    Anchor {
        scope: "vaults.Contents",
        n: 0,
    },
    Anchor {
        scope: "vaults.Codes",
        n: 0,
    },
    Anchor {
        scope: "vaults.Gpg",
        n: 1,
    },
];
