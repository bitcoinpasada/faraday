//! The flows in progress the area holds, for the destinations' counts (`docs/FLOWS.md`, "Flows
//! in progress"): which tab each stands under, and which are one flow.

use faraday_kernel::session::{self, Release};
use faraday_kernel::{Ctx, Effects, KeyId, View, WalletId};

use crate::{Msg, Out, Page, State};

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
    /// The page the flow counted as Make a new wallet's stands on: its own, the Back up it ends in,
    /// or the wallet's backup flow, which is all of it that a lock leaves.
    #[must_use]
    pub fn make_page(&self) -> Page {
        if self.create.begun() {
            Page::Create
        } else if self.backup.begun() && self.backup.inner().after_create() {
            Page::Backup
        } else if self.backup_flow.inner().begun_by_tab().0 > 0 {
            Page::BackupFlow
        } else {
            Page::Create
        }
    }

    /// The flows in progress here, one each, in the order the counts of
    /// [`State::in_progress`] list them: what the session pane's In progress group resumes.
    #[must_use]
    pub fn begun(&self) -> Vec<session::Going> {
        use session::Going;
        let (wallet_flows, tools) = self.backup_flow.inner().begun_by_tab();
        let backed = self.backup.begun();
        let after_create = backed && self.backup.inner().after_create();
        let mut flows = Vec::new();
        if self.create.begun() || after_create || wallet_flows > 0 {
            flows.push(Going::Create);
        }
        if self.restore.begun() {
            flows.push(Going::Restore);
        }
        if backed && !after_create {
            flows.push(Going::Backup);
        }
        if tools > 0 {
            flows.push(Going::Keys);
        }
        if self.spend_backup.begun() {
            flows.push(Going::Spend);
        }
        flows
    }
}

impl State {
    /// What the row of `going` is named by where it is a backup flow left on its own, all of a
    /// wallet's backup that a lock leaves or a key's from Tools: whose backup it is. None while the
    /// flow is a part of making the wallet or of its Back up, and for any other flow.
    #[must_use]
    pub fn begun_name(
        &self,
        going: session::Going,
        s: &faraday_strings::Strings,
    ) -> Option<faraday_text::Text> {
        use session::Going;
        let flow = self.backup_flow.inner();
        match going {
            Going::Create if self.make_page() == Page::BackupFlow => flow.row_name(true, s),
            Going::Keys => flow.row_name(false, s),
            _ => None,
        }
    }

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

/// The wallet whose backup **Back up this key** opens for key `id`, with the key's fingerprint, of
/// the wallets whose backup keeps its seed: one whose backup was left part way, else, for a key
/// not held, a single-key one whose seed alone gives it back, else the first. A key held for its
/// backup is held by each of them, so the first is taken.
pub(crate) fn wallet_for_key(
    id: KeyId,
    view: &View<'_>,
) -> Option<(WalletId, faraday_bip::keys::Fingerprint)> {
    let shown = view.session.key(id)?;
    let held = shown.held;
    let key = view
        .session
        .keys()
        .all()
        .find(|k| k.fingerprint == shown.fingerprint)?;
    view.session
        .wallets()
        .iter()
        .filter(|w| session::backs_up(w, key))
        .min_by_key(|w| {
            if view.facts.backups.part_way(w) {
                0
            } else if held || faraday_backup::seed_gives_wallet(view, w.id) {
                1
            } else {
                2
            }
        })
        .map(|w| (w.id, key.fingerprint))
}
