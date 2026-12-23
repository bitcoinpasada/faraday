use faraday_kernel::{AtLock, Carried, Ctx, Feature};

/// What the backup flow's start tells, in its own messages.
pub(crate) type FlowFx = faraday_kernel::Effects<
    <faraday_backup_flow::BackupFlow as Feature>::Msg,
    <faraday_backup_flow::BackupFlow as Feature>::Out,
>;

/// What Make a new wallet's start tells, in its own messages: after a move, its page and the
/// cosigner it carried.
pub(crate) type CreateFx = faraday_kernel::Effects<
    <faraday_create::MakeWallet as Feature>::Msg,
    <faraday_create::MakeWallet as Feature>::Out,
>;

/// What Restore's start tells, in its own messages: after a move, its page and the description
/// it carried.
pub(crate) type RestoreFx = faraday_kernel::Effects<
    <faraday_restore::Restore as Feature>::Msg,
    <faraday_restore::Restore as Feature>::Out,
>;

/// What Spend from a backup's start tells, in its own messages: after a lock, its page.
pub(crate) type SpendBackupFx = faraday_kernel::Effects<
    <faraday_spend_backup::SpendBackup as Feature>::Msg,
    <faraday_spend_backup::SpendBackup as Feature>::Out,
>;

/// The starts' effects that say something: the backup flow's, Make a new wallet's, Restore's and
/// Spend from a backup's.
pub(crate) struct Starts {
    pub(crate) flow: FlowFx,
    pub(crate) create: CreateFx,
    pub(crate) restore: RestoreFx,
    pub(crate) spend_backup: SpendBackupFx,
}

use crate::asked::Asked;

/// Whether a child is built: its `update`, `notice`, `refuses` and `carry` are no longer stubs.
/// A child that is not built is told nothing and answers nothing, so no message or notice of
/// its reaches a `todo!()`; the ticket that builds a child sets its line to `true` (09 §4.6).
pub(crate) mod built {
    pub(crate) const WALLETS: bool = true;
    pub(crate) const CREATE: bool = true;
    pub(crate) const RESTORE: bool = true;
    pub(crate) const SEEDS: bool = true;
    pub(crate) const CORE_IMPORT: bool = true;
    /// Check an address and what a scan's answer is for.
    pub(crate) const CHECK_ADDRESS: bool = true;
    /// Explore: its page, its search, its eyes and the wallet it makes.
    pub(crate) const EXPLORE: bool = true;
    pub(crate) const SILENT: bool = true;
    pub(crate) const BACKUP: bool = true;
    pub(crate) const BACKUP_FLOW: bool = true;
    pub(crate) const BACKUPS_LIST: bool = true;
    pub(crate) const SPEND_BACKUP: bool = true;
}

#[derive(AtLock)]
/// What the wallets composite holds: each child's state and what is in flight.
pub struct State {
    #[lock(kept)]
    pub(crate) wallets: faraday_wallets::State,
    #[lock(kept)]
    pub(crate) create: faraday_create::State,
    #[lock(kept)]
    pub(crate) restore: faraday_restore::State,
    #[lock(kept)]
    pub(crate) seeds: faraday_seeds::State,
    #[lock(kept)]
    pub(crate) public_files: faraday_public_files::State,
    #[lock(kept)]
    pub(crate) core_import: faraday_core_import::State,
    #[lock(kept)]
    pub(crate) addresses: faraday_addresses::State,
    #[lock(kept)]
    pub(crate) check: faraday_addresses::CheckState,
    #[lock(kept)]
    pub(crate) silent: faraday_silent::State,
    #[lock(kept)]
    pub(crate) backup: faraday_backup::State,
    #[lock(kept)]
    pub(crate) backup_flow: faraday_backup_flow::State,
    #[lock(kept)]
    pub(crate) backups_list: faraday_backups_list::State,
    #[lock(kept)]
    pub(crate) spend_backup: faraday_spend_backup::State,
    /// The reveal and the scan in flight, and which child asked each.
    #[lock(kept)]
    pub(crate) asked: Asked,
    /// A register sheet's ticks waiting for their wallet to reach the Wallets feature.
    #[lock(kept)]
    pub(crate) ticks: crate::ticks::TicksWaiting,
}

impl State {
    /// Every child started from what the last build carried. What a child's start tells is
    /// nothing yet but the backup flow's: it says once that a kept backup was dropped, and the
    /// composite lifts that.
    /// The state, and the starts' effects: the backup flow's, Make a new wallet's, Restore's and
    /// Spend from a backup's.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Starts) {
        let (backup_flow, flow_fx) =
            <faraday_backup_flow::BackupFlow as Feature>::start(carried, cx);
        let (create, create_fx) = <faraday_create::MakeWallet as Feature>::start(carried, cx);
        let (restore, restore_fx) = <faraday_restore::Restore as Feature>::start(carried, cx);
        let (spend_backup, spend_backup_fx) =
            <faraday_spend_backup::SpendBackup as Feature>::start(carried, cx);
        let state = State {
            wallets: <faraday_wallets::Wallets as Feature>::start(carried, cx).0,
            create,
            restore,
            seeds: <faraday_seeds::Seeds as Feature>::start(carried, cx).0,
            public_files: <faraday_public_files::PublicFiles as Feature>::start(carried, cx).0,
            core_import: <faraday_core_import::CoreImport as Feature>::start(carried, cx).0,
            addresses: <faraday_addresses::Addresses as Feature>::start(carried, cx).0,
            check: <faraday_addresses::Check as Feature>::start(carried, cx).0,
            silent: <faraday_silent::Silent as Feature>::start(carried, cx).0,
            backup: <faraday_backup::BackUp as Feature>::start(carried, cx).0,
            backup_flow,
            backups_list: <faraday_backups_list::BackupsList as Feature>::start(carried, cx).0,
            spend_backup,
            asked: Asked::default(),
            ticks: crate::ticks::TicksWaiting::default(),
        };
        let starts = Starts {
            flow: flow_fx,
            create: create_fx,
            restore: restore_fx,
            spend_backup: spend_backup_fx,
        };
        (state, starts)
    }

    /// Back up's state and the backup flow's, for the backup model test.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn backups_for_tests(&self) -> (&faraday_backup::State, &faraday_backup_flow::State) {
        (&self.backup, &self.backup_flow)
    }

    /// The identifiers of the codex32 sets the backup in progress places, which the keys area's
    /// makers take none of. A lookup.
    #[must_use]
    pub fn plan_codex32(&self) -> Vec<[u8; 4]> {
        self.backup.inner().codex32_identifiers()
    }

    /// Whether a GPG key's backup flow is in progress, which Tools' GPG key tile resumes.
    #[must_use]
    pub fn gpg_resumable(&self) -> bool {
        self.backup_flow
            .inner()
            .resumable(faraday_backup_flow::Kind::Gpg)
    }

    /// Whether Secure Boot keys' backup flow is in progress, which Tools' Secure Boot tile resumes.
    #[must_use]
    pub fn secure_boot_resumable(&self) -> bool {
        self.backup_flow
            .inner()
            .resumable(faraday_backup_flow::Kind::SecureBoot)
    }

    /// Whether `page`'s step has a press that draws the system's randomness.
    #[must_use]
    pub fn draws_at_press(&self, page: crate::Page) -> bool {
        match page {
            crate::Page::Backup => self.backup.inner().draws_at_press(),
            crate::Page::BackupFlow => self.backup_flow.inner().draws_at_press(),
            _ => false,
        }
    }

    /// The guide's section of the step the page on show stands at: a flow's step, none where the
    /// page is no flow or the flow's guide page has no section for the step.
    #[must_use]
    pub fn guide_part(&self, page: crate::Page) -> Option<&'static str> {
        match page {
            crate::Page::Create => self.create.guide_part(),
            crate::Page::BackupFlow => self.backup_flow.guide_part(),
            crate::Page::Restore => self.restore.guide_part(),
            crate::Page::CoreWallet => self.core_import.guide_part(),
            crate::Page::CheckAddress => self.check.guide_part(),
            crate::Page::Silent => self.silent.guide_part(),
            crate::Page::SpendBackup => self.spend_backup.guide_part(),
            _ => None,
        }
    }

    /// Whether `msg`, pressed with a stick in, is one of Back up's or of the backup flow's that
    /// waits under the Pull sheet (`faraday_backup::waits_for_the_stick`,
    /// `faraday_backup_flow::waits_for_the_stick`).
    #[must_use]
    pub fn waits_for_the_stick(&self, msg: &crate::Msg) -> bool {
        match msg {
            crate::Msg::Backup(m) => faraday_backup::waits_for_the_stick(&self.backup, m),
            crate::Msg::Press(crate::Press::Backup(p)) => faraday_backup::waits_for_the_stick(
                &self.backup,
                &faraday_backup::Msg::from(p.clone()),
            ),
            crate::Msg::BackupFlow(m) => faraday_backup_flow::waits_for_the_stick(m),
            crate::Msg::Press(crate::Press::BackupFlow(p)) => {
                faraday_backup_flow::waits_for_the_stick(&faraday_backup_flow::Msg::from(p.clone()))
            }
            _ => false,
        }
    }

    /// Whether the Sweep sheet can open on the private key `code` holds and lose no other: costs
    /// what reading a WIF costs.
    ///
    /// # Errors
    /// Why it cannot.
    pub fn takes_sweep(
        &self,
        code: &[u8],
        cx: &faraday_kernel::Ctx<'_>,
    ) -> Result<(), faraday_seeds::SweepProblem> {
        faraday_seeds::takes_card(&self.seeds, code, cx)
    }

    /// Whether the Sweep sheet is up, over whatever page is shown.
    #[must_use]
    pub fn sweep_open(&self) -> bool {
        self.seeds.sweep().up().is_some()
    }

    /// Whether the Sweep sheet is kept off the screen: the page it was up over was left, and
    /// what it holds waits for that page or a lock (03 A13).
    #[must_use]
    pub fn sweep_away(&self) -> bool {
        self.seeds.sweep().away()
    }
}

impl State {
    /// Whether the scan in flight is Spend from a backup's: its codes are routed by their kind.
    #[must_use]
    pub fn spend_scans(&self) -> bool {
        self.asked.spend_scans()
    }

    /// Whether the scan in flight is a key slot's of Make a new wallet: a seed or a share it reads
    /// is routed by its kind.
    #[must_use]
    pub fn slot_scans(&self) -> bool {
        self.asked.slot_scans()
    }

    /// Whether a slot of the wallet being made waits for a cosigner's key, which Home's Scan then
    /// takes too.
    #[must_use]
    pub fn awaits_cosigner(&self) -> bool {
        self.create.inner().awaits_cosigner()
    }

    /// Costs a read of the text's keys, and for a descriptor a parse. Whether `text`, a wallet's
    /// description, holds the key the slot that waits can take; any other loads as a wallet.
    #[must_use]
    pub fn awaits_key_of(&self, text: &str, cx: &Ctx<'_>) -> bool {
        self.create.inner().awaits_key_of(text, cx)
    }
}
