use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::Confirm;
use faraday_kernel::{AtLock, Flow, Holds, WalletId};
use faraday_text::Text;
use faraday_ways_in::{SlotRefusal, Wants};

use crate::{Kind, Step};

/// The highest account a seed's keys are taken at: a hardened step's index.
pub(crate) const MOST_ACCOUNT: u32 = u32::MAX >> 1;

/// The steps, in order, with Quorum for a multisig alone.
const SINGLE: [Step; 5] = [
    Step::Kind,
    Step::Description,
    Step::Seeds,
    Step::Check,
    Step::Done,
];
const MULTI: [Step; 6] = [
    Step::Kind,
    Step::Quorum,
    Step::Description,
    Step::Seeds,
    Step::Check,
    Step::Done,
];

/// Restore's own state: what is chosen and what is in hand. Nothing here is secret: the seeds
/// typed are Add a key's, and Restore holds the fingerprints of those it took (`main`'s
/// `RestoreState`, whose seeds are the session's keys).
pub struct Restore {
    pub(crate) kind: Kind,
    /// Signatures needed.
    pub(crate) m: u8,
    /// Keys.
    pub(crate) n: u8,
    pub(crate) at: Step,
    /// Steps closed as done.
    pub(crate) done: [bool; 6],
    /// The seeds taken, one for each filled slot.
    pub(crate) taken: Vec<Fingerprint>,
    /// Kind's More kinds is expanded.
    pub(crate) more_kinds: bool,
    /// The open slot's Other forms is expanded.
    pub(crate) slot_forms: bool,
    /// The last key the slot refused.
    pub(crate) problem: Option<SlotRefusal>,
    /// The account the seeds' keys are taken at.
    pub(crate) account: u32,
    /// The Account row's Change is pressed: its stepper stands in its place.
    pub(crate) account_open: bool,
    /// The wallet made from the seeds, once the session holds it.
    pub(crate) made: Option<Made>,
    /// The wallet waits for the person's confirmation (F254): Make the wallet confirms it.
    pub(crate) confirm: Option<Confirm>,
    /// Why the last make or mark was refused.
    pub(crate) failed: Option<crate::Refusal>,
    /// A change asked of the session and not yet answered.
    pub(crate) asking: bool,
}

/// The wallet Make the wallet put in the session: what Check shows of it, worked out once.
pub(crate) struct Made {
    /// The wallet's handle.
    pub(crate) wallet: WalletId,
    /// The path its keys were taken at.
    pub(crate) path: Text,
    /// Its first receive addresses.
    pub(crate) addresses: Vec<Text>,
    /// Check was answered: `Some(true)` where the wallet matches and is marked checked,
    /// `Some(false)` where there was nothing to compare.
    pub(crate) checked: Option<bool>,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Restore>;

impl Restore {
    /// A fresh Restore, open on Kind with a single key ticked.
    pub(crate) fn new() -> Restore {
        Restore {
            kind: Kind::default(),
            m: 1,
            n: 1,
            at: Step::Kind,
            done: [false; 6],
            taken: Vec::new(),
            more_kinds: false,
            slot_forms: false,
            problem: None,
            account: 0,
            account_open: false,
            made: None,
            confirm: None,
            failed: None,
            asking: false,
        }
    }

    /// The steps this kind has, in order.
    pub(crate) fn steps_list(&self) -> Vec<Step> {
        if self.kind.multi() {
            MULTI.to_vec()
        } else {
            SINGLE.to_vec()
        }
    }

    /// The step after `step` in this kind's list.
    pub(crate) fn after(&self, step: Step) -> Option<Step> {
        let list = self.steps_list();
        let at = list.iter().position(|s| *s == step)?;
        list.get(at + 1).copied()
    }

    /// Closes `step` as done and opens the next.
    pub(crate) fn next(&mut self, step: Step) {
        self.done[step.index()] = true;
        if let Some(next) = self.after(step) {
            self.at = next;
        }
    }

    /// How many slots are filled, of how many.
    pub(crate) fn filled(&self) -> (usize, usize) {
        (self.taken.len(), usize::from(self.n.max(1)))
    }

    /// What the open slot takes: a seed already taken again, a new one only while a slot is empty.
    pub(crate) fn wants(&self) -> Wants {
        Wants::Seeds {
            taken: self.taken.clone(),
            room: self.taken.len() < usize::from(self.n.max(1)),
        }
    }
}

/// How the step is numbered in `done`.
impl Step {
    pub(crate) fn index(self) -> usize {
        match self {
            Step::Kind => 0,
            Step::Quorum => 1,
            Step::Description => 2,
            Step::Seeds => 3,
            Step::Check => 4,
            Step::Done => 5,
        }
    }
}

impl AtLock for Restore {
    fn holds(&self) -> Holds {
        // Restore holds no secret: the fingerprints of the seeds taken are public and the seeds
        // are Add a key's. A lock drops what is in hand.
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Restore::new();
    }
}
