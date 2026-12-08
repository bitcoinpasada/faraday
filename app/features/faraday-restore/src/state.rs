use faraday_bip::keys::Fingerprint;
use faraday_kernel::{AtLock, Flow, Holds};
use faraday_ways_in::{SlotRefusal, Wants};

use crate::{Kind, Step};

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
    // No passphrase field.
    fn stick_arrived(&mut self) {}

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
