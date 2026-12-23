use std::collections::VecDeque;

use faraday_kernel::{AtLock, ChangeId, Public};
use faraday_keys::vault::VaultId;
use faraday_text::Text;

use crate::outcome::{Outcome, Outcomes};
use crate::seals::Seen;

/// An open vault the lock is to seal: its handle in the store and the name its file is written
/// under.
#[derive(Public, PartialEq, Eq)]
pub struct Target {
    /// The vault's handle.
    pub id: VaultId,
    /// The vault's name.
    pub name: Text,
    /// The edits of the vault not taken back (the vault area's count).
    pub edits: usize,
    /// In a lock that does not seal (Lock without saving or without sealing): the Lock sheet
    /// named this vault, or the seals wait for randomness, so it is let go. Every other changed
    /// vault is still sealed (`main`'s `lock_named`).
    pub named: bool,
    /// The vaults an item moved out of this one waits in: this vault is sealed after them, and
    /// let go unsealed with any of them that is, so that its last sealed file still holds the
    /// item (`main`'s `moved_waits_for`, `docs/VAULT.md` 7.2).
    pub waits_for: Vec<VaultId>,
}

/// The seals of one lock, or of one vault, waiting and running (`main`'s `SealRun`). Holds no
/// randomness and no key: the draw, the job and its answer each finish inside one event.
#[derive(Public)]
pub(crate) struct Run {
    /// Vaults not yet met.
    pub(crate) queue: VecDeque<Target>,
    /// The vault whose draw or job is out.
    pub(crate) running: Option<Target>,
    /// The runtime's `Close`, answered once when the queue is empty (05 §7.2 step 3).
    pub(crate) close: Option<ChangeId>,
    /// Whether the lock seals. A lock that does not (Lock without saving) lets go only the
    /// vaults it names (`Target::named`) and seals the rest.
    pub(crate) seal: bool,
    /// The lock is the idle timer's: no one is there to ask, so what cannot be sealed is let go.
    pub(crate) idle: bool,
    /// The vaults whose new memory step an idle lock's seal could not allocate, whatever was read
    /// as free: the next reading is for the file's own step.
    pub(crate) step_failed: Vec<VaultId>,
    /// The vaults an idle lock seals without their new memory step, with that step in KiB: it is
    /// put back where the vault is not sealed after all.
    pub(crate) step_dropped: Vec<(VaultId, u32)>,
    /// The vaults this run let go unsealed: an original waiting for one is let go with it.
    pub(crate) lost: Vec<VaultId>,
    /// What the vault being sealed holds, read as its job was made.
    pub(crate) kept: Option<crate::outcome::Kept>,
}

/// What the seal holds: the run under way, what this lock did and what the last one did.
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    pub(crate) run: Option<Run>,
    /// The count and digest of the file in the Outbox's hands, until it answers.
    #[lock(public)]
    pub(crate) pending: Option<(u64, [u8; 32])>,
    #[lock(public)]
    pub(crate) outcomes: Vec<Outcome>,
    /// The vault a person's lock stopped at for want of memory, and the MiB it needs, until the
    /// vault owner has taken it (`main`'s `Stuck::Short`).
    #[lock(public)]
    pub(crate) short: Option<(VaultId, u32)>,
    #[lock(public)]
    pub(crate) last: Outcomes,
    /// The lock's `Close` was answered as closed (every vault met), not stopped: any vault still
    /// open was let go unsealed and is wiped with the rest.
    #[lock(public)]
    pub(crate) closed: bool,
    /// The file the Outbox took for the vault sealed last, until its owner takes it: a vault
    /// sealed alone for a new passphrase is unlocked once from it (F301).
    #[lock(public)]
    pub(crate) written: Option<(VaultId, faraday_kernel::FileId)>,
    /// What the session knows of every vault seen, for the `seals` lines the plans take as their
    /// vaults are sealed: the composite's at the run's start, and each vault the run seals.
    #[lock(public)]
    pub(crate) seen: Vec<Seen>,
    /// The vaults the run gave a new `seals` line, until the composite has counted the change.
    #[lock(public)]
    pub(crate) lined: Vec<VaultId>,
}

impl State {
    pub(crate) fn new(last: Outcomes) -> State {
        State {
            run: None,
            pending: None,
            outcomes: Vec::new(),
            short: None,
            last,
            closed: false,
            written: None,
            seen: Vec::new(),
            lined: Vec::new(),
        }
    }

    /// What the session knows of every vault seen, told before a run starts (`docs/VAULT.md` §11).
    pub fn know(&mut self, seen: Vec<Seen>) {
        self.seen = seen;
    }

    /// The vaults whose plans the run gave a new `seals` line since the last take: each holds a
    /// change its owner counts.
    pub fn take_lined(&mut self) -> Vec<VaultId> {
        core::mem::take(&mut self.lined)
    }

    /// Whether a seal is under way: one run at a time (`main`: `vault_lock_one` is false while
    /// sealing).
    pub fn sealing(&self) -> bool {
        self.run.is_some()
    }

    /// Whether the lock's `Close` was answered as closed (see the field), taken once.
    pub fn take_closed(&mut self) -> bool {
        core::mem::take(&mut self.closed)
    }

    /// The vault a person's lock just stopped at for want of memory, with the MiB it needs: taken
    /// once, by the vault owner, which keeps it until the vault changes.
    pub fn take_short(&mut self) -> Option<(VaultId, u32)> {
        self.short.take()
    }

    /// The file the Outbox took for vault `id`'s seal, taken once.
    pub fn take_written(&mut self, id: VaultId) -> Option<faraday_kernel::FileId> {
        match self.written {
            Some((v, file)) if v == id => {
                self.written = None;
                Some(file)
            }
            _ => None,
        }
    }

    /// A seal of vault `id` ran out of memory and needs `mib`: what a person's lock that stopped
    /// there leaves (`run::stop`), for a test of the composite's wiring to leave without a worker
    /// that can run short.
    #[doc(hidden)]
    pub fn ran_short(&mut self, id: VaultId, mib: u32) {
        self.short = Some((id, mib));
    }

    /// What this lock did so far.
    pub fn outcomes(&self) -> &[Outcome] {
        &self.outcomes
    }

    /// What the lock before this build did, for the Locked sheet.
    pub fn last(&self) -> &Outcomes {
        &self.last
    }
}
