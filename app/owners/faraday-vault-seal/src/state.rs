use std::collections::VecDeque;

use faraday_kernel::{AtLock, ChangeId};
use faraday_keys::vault::VaultId;
use faraday_text::Text;

use crate::outcome::{Outcome, Outcomes};

/// An open vault the lock is to seal: its handle in the store and the name its file is written
/// under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub id: VaultId,
    pub name: Text,
    /// The edits of the vault not taken back (the vault area's count).
    pub edits: usize,
}

/// The seals of one lock, or of one vault, waiting and running (`main`'s `SealRun`). Holds no
/// randomness and no key: the draw, the job and its answer each finish inside one event.
pub(crate) struct Run {
    /// Vaults not yet met.
    pub(crate) queue: VecDeque<Target>,
    /// The vault whose draw or job is out.
    pub(crate) running: Option<Target>,
    /// The runtime's `Close`, answered once when the queue is empty (05 §7.2 step 3).
    pub(crate) close: Option<ChangeId>,
    /// Whether the lock seals (a Lock without saving closes without writing).
    pub(crate) seal: bool,
    /// The lock is the idle timer's: no one is there to ask, so what cannot be sealed is let go.
    pub(crate) idle: bool,
    /// The vaults an idle lock sealed again without their new memory step.
    pub(crate) step_dropped: Vec<VaultId>,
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
    pub(crate) short: Option<(Text, u32)>,
    #[lock(public)]
    pub(crate) last: Outcomes,
}

impl State {
    pub(crate) fn new(last: Outcomes) -> State {
        State {
            run: None,
            pending: None,
            outcomes: Vec::new(),
            short: None,
            last,
        }
    }

    /// Whether a seal is under way: one run at a time (`main`: `vault_lock_one` is false while
    /// sealing).
    pub fn sealing(&self) -> bool {
        self.run.is_some()
    }

    /// The vault a person's lock just stopped at for want of memory, with the MiB it needs: taken
    /// once, by the vault owner, which keeps it until the vault changes.
    pub fn take_short(&mut self) -> Option<(Text, u32)> {
        self.short.take()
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
