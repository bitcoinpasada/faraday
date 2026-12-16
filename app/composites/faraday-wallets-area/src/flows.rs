//! The flows in progress the area holds, for the destinations' counts (`docs/FLOWS.md`, "Flows
//! in progress"): which tab each stands under, and which are one flow.

use faraday_kernel::session::Release;
use faraday_kernel::{Ctx, Effects, KeyId};

use crate::{Msg, Out, State};

/// How many flows in progress the wallets area holds, by the tab each stands under.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InProgress {
    /// Under Wallets: Make a new wallet (with the vaults it sets up and the Back up it ends in,
    /// one flow), Restore, a wallet's Back up on its own.
    pub wallets: usize,
    /// Under Tools: a GPG key's or Secure Boot keys' backup flow.
    pub tools: usize,
    /// Spend from a backup is begun: one flow with the Spend tab's, counted where Spend is.
    pub spend_backup: bool,
}

impl State {
    /// Whether the backup flow on show is one Tools begins (a GPG key's or Secure Boot keys'),
    /// whose way back with nothing before it is Tools.
    #[must_use]
    pub fn backup_flow_on_tools(&self) -> bool {
        self.backup_flow.inner().on_tools()
    }

    /// Each GPG key a backup flow here made, by its fingerprint, with how far it is written.
    #[must_use]
    pub fn gpg_backups(&self) -> Vec<faraday_kernel::vaults::GpgBackup> {
        self.backup_flow.inner().gpg_backups()
    }

    /// The backup of the key of `kind` known by `subject`, where a backup flow here made it
    /// (a key's page says how far it is written, `docs/BACKUP-FLOW.md` §8).
    #[must_use]
    pub fn key_backup(
        &self,
        kind: faraday_backup_flow::Kind,
        subject: &[u8],
    ) -> Option<faraday_backup_flow::KeyBackup> {
        self.backup_flow.inner().key_backup(kind, subject)
    }

    /// A quorum of key `key`'s shares is typed back, or its backup on paper is done: its own wait
    /// ends, and never the one of a wallet's backup, which lasts until every stick is written (`main`'s `release_made` beside
    /// its `flow_held`).
    pub(crate) fn checked(&self, key: KeyId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let kept = cx
            .view
            .session
            .key(key)
            .is_none_or(|k| self.backup_flow.inner().keeps(k.fingerprint));
        if kept {
            return Effects::none();
        }
        Effects::none().change(Release(key), (), |(), ()| Msg::Released)
    }

    /// The flows in progress here, by tab.
    #[must_use]
    pub fn in_progress(&self) -> InProgress {
        let (wallet_flows, tools) = self.backup_flow.inner().begun_by_tab();
        let backed = self.backup.begun();
        let after_create = backed && self.backup.inner().after_create();
        // Make a new wallet, the Back up it ends in and the backup flow of its keys are one
        // flow: a wallet made and not yet backed up is still the one being made.
        let make = self.create.begun() || after_create || wallet_flows > 0;
        InProgress {
            wallets: usize::from(make)
                + usize::from(self.restore.begun())
                + usize::from(backed && !after_create),
            tools,
            spend_backup: self.spend_backup.begun(),
        }
    }
}

impl State {
    /// The sticks the backup flow in progress waits for, for the stick pills.
    #[must_use]
    pub fn backup_sticks(&self) -> Option<faraday_backup_flow::SticksWanted> {
        self.backup_flow.inner().sticks_wanted()
    }

    /// The numbers of the backup flow's sticks that are in, for the stick pills.
    #[must_use]
    pub fn backup_sticks_in(&self, listed: &[faraday_port::storage::StickInfo]) -> Vec<usize> {
        self.backup_flow.inner().sticks_in(listed)
    }
}
