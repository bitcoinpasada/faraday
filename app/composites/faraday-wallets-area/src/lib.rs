//! The wallets composite of the device app: the Wallets tab, Make a new wallet, Restore, seeds, public files, a Core wallet, addresses, silent payments and the backups.
//! Section 09 §4.6: the composite's shape (03 §6, 06 §4.2).
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod asked;
mod backups;
mod flows;
#[cfg(test)]
mod held_tests;
mod model;
mod msg;
mod notes;
mod page;
mod present;
mod state;
#[cfg(test)]
mod tests;
mod ticks;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use asked::{Ask, Asker};
pub use faraday_backups_list::{Receipt as BackupsReceipt, Visit as BackupsVisit};
pub use flows::InProgress;
pub use model::{Body, Over};
pub use msg::{Msg, Out, Press};
pub use present::{anchor, body, over};
pub use state::State;
pub use update::{Refusal, Told};

/// The feature: `Feature`.
pub struct Wallets;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Wallets start page.
    WalletsStart,
    /// The Wallets page.
    Wallets,
    /// The Create a wallet page.
    Create,
    /// The Restore a wallet page.
    Restore,
    /// The core wallet import page.
    CoreWallet,
    /// The Explore page.
    Explore,
    /// The Check an address page.
    CheckAddress,
    /// The silent payments page.
    Silent,
    /// The backup page.
    Backup,
    /// The backup flow page.
    BackupFlow,
    /// The backups list page.
    Backups,
    /// The spend backup page.
    SpendBackup,
}

impl Page {
    /// Whether a stick arriving while this page is shown is taken by the page and not by the
    /// stick visit: the backup flow, at any step (Back up's plan, board and writing, and the
    /// flow page beside it).
    #[must_use]
    pub fn takes_stick(&self) -> bool {
        matches!(self, Page::Backup | Page::BackupFlow)
    }
}

/// The jobs the composite starts: none.
pub const JOBS: &[JobKind] = &[];
/// The values the composite carries over a lock: Spend from a backup's, where it stood.
pub const CARRY: &[CarryName] = &[faraday_spend_backup::CARRY[0]];
/// The anchors the composite declares: none.
pub const ANCHORS: &[Anchor] = &[];
