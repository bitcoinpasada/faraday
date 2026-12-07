use faraday_kernel::shared::Changed;
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FlowFx, Notice, Onward, Public, StepFlow, Steps, View,
    Width, session,
};
use faraday_ways_in::Opening;

use crate::kind::MAX_KEYS;
use crate::msg::Count;
use crate::{Kind, Out, Own, Restore, Slot};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// The step where the kind of wallet is chosen.
    Kind,
    /// A multisig's quorum.
    Quorum,
    /// The step where the wallet's description is given.
    Description,
    /// The seeds, one for each key of the wallet.
    Seeds,
    /// The step where the restored wallet is checked.
    Check,
    /// The step where the wallet is made.
    Done,
}

/// Why a step or a message is refused: nothing of Restore's own is, yet (Make the wallet, which
/// refuses while slots are open, is not built).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refusal {}

/// The value an answered step shows in Your choices.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The kind chosen.
    Kind(Kind),
    /// The signatures needed, of the keys.
    Quorum {
        /// The signatures needed.
        m: u8,
        /// The number of keys.
        n: u8,
    },
    /// No description: the wallet comes from the seeds alone.
    NoDescription,
    /// Slots filled, of all.
    Filled {
        /// The slots filled.
        here: u8,
        /// The slots in all.
        all: u8,
    },
}

impl Restore {
    /// A Kind row pressed: the kind, and the quorum a multisig starts at. A kind pressed moves
    /// on; one that is not in the list is ignored.
    fn choose_kind(&mut self, i: u8) {
        let Some(&kind) = Kind::ALL.get(usize::from(i)) else {
            return;
        };
        if self.holds_more_than(kind) {
            return;
        }
        let was = self.kind;
        self.kind = kind;
        if was.multi() != kind.multi() || was.all_sign() != kind.all_sign() {
            self.n = (if kind.multi() { 3 } else { 1 }).max(self.least());
            self.m = Kind::majority(self.n);
        }
        if kind.all_sign() {
            self.m = self.n;
        }
        self.problem = None;
        self.next(crate::Step::Kind);
    }

    /// The fewest keys the wallet takes: as many as the seeds taken, and two for a multisig
    /// (`main`'s `least`).
    pub(crate) fn least(&self) -> u8 {
        let taken = u8::try_from(self.taken.len())
            .unwrap_or(MAX_KEYS)
            .min(MAX_KEYS);
        taken.max(if self.kind.multi() { 2 } else { 1 })
    }

    /// Whether `kind` is a single key while more than one seed is taken: refused, as the seeds
    /// would be more than its one key.
    pub(crate) fn holds_more_than(&self, kind: Kind) -> bool {
        !kind.multi() && self.taken.len() > 1
    }

    /// The keys stepped: a multisig has from 2 to 15, never fewer than the seeds taken, and a
    /// majority signs unless the person chose otherwise.
    fn step_keys(&mut self, by: Count) {
        let n = match by {
            Count::Fewer => self.n.saturating_sub(1),
            Count::More => self.n.saturating_add(1),
        }
        .clamp(self.least().max(2), MAX_KEYS);
        if n != self.n {
            if self.m == Kind::majority(self.n) || self.m > n || self.m == 0 {
                self.m = Kind::majority(n);
            }
            self.n = n;
        }
        if self.kind.all_sign() {
            self.m = self.n;
        }
    }

    /// The signatures stepped: from 1 to the keys; every key for MuSig2.
    fn step_signatures(&mut self, by: Count) {
        if self.kind.all_sign() {
            return;
        }
        self.m = match by {
            Count::Fewer => self.m.saturating_sub(1),
            Count::More => self.m.saturating_add(1),
        }
        .clamp(1, self.n.max(1));
    }

    /// The seeds make the wallet: nothing comes from a description. The seeds taken so far go
    /// with the answer being chosen again.
    fn seeds_alone(&mut self) {
        self.taken.clear();
        self.problem = None;
        self.done[crate::Step::Seeds.index()] = false;
        self.next(crate::Step::Description);
    }

    /// Open Add a key for the open slot, on `form` where one was pressed.
    fn open_slot(&self, form: Option<u8>) -> FlowFx<Restore> {
        FlowFx::<Restore>::none().out(Out::Slot(Slot {
            opening: Opening::RestoreSlot,
            form,
            wants: self.wants(),
        }))
    }

    /// Add a key's answer: the seed taken for a slot, unless the slots refuse it (`main`'s
    /// `restore_took`, with the fingerprint alone: the whole key was matched before it loaded).
    fn took(&mut self, fp: faraday_bip::keys::Fingerprint) {
        if let Some(why) = self.wants().refusal(fp, None) {
            self.problem = Some(why);
            return;
        }
        if !self.taken.contains(&fp) {
            self.taken.push(fp);
        }
        self.problem = None;
        self.slot_forms = false;
    }
}

impl StepFlow for Restore {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: self.steps_list(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        let reached = self.done[s.index()] || self.at == s;
        match s {
            Step::Kind => self.done[s.index()].then_some(Answer::Kind(self.kind)),
            Step::Quorum => reached.then_some(Answer::Quorum {
                m: self.m,
                n: self.n,
            }),
            Step::Description => self.done[s.index()].then_some(Answer::NoDescription),
            Step::Seeds => reached.then(|| {
                let (here, all) = self.filled();
                Answer::Filled {
                    here: u8::try_from(here).unwrap_or(u8::MAX),
                    all: u8::try_from(all).unwrap_or(u8::MAX),
                }
            }),
            Step::Check | Step::Done => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.done.iter().any(|d| *d) || !self.taken.is_empty()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn width(&self, _s: Step) -> Width {
        Width::Column
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (Restore, FlowFx<Restore>) {
        (Restore::new(), FlowFx::<Restore>::none())
    }

    fn onward(&self, _view: &View<'_>) -> Onward<Refusal> {
        // The quorum holds several values; Kind is one choice and moves on by itself.
        match self.at {
            Step::Quorum => Onward::Ready,
            Step::Kind | Step::Seeds | Step::Description | Step::Check | Step::Done => {
                Onward::Hidden
            }
        }
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<Restore>, Refusal> {
        match self.at {
            Step::Kind | Step::Quorum => self.next(self.at),
            // Make the wallet from the seeds is not built: with every slot filled there is
            // nothing yet to go on to, and the card draws no way to ask.
            Step::Seeds | Step::Description | Step::Check | Step::Done => {}
        }
        Ok(FlowFx::<Restore>::none())
    }

    fn back(&mut self) -> Back {
        let list = self.steps_list();
        match list.iter().position(|s| *s == self.at) {
            Some(i) if i > 0 => {
                self.at = list[i - 1];
                self.problem = None;
                Back::Stepped
            }
            _ => Back::Leave,
        }
    }

    /// A row of Your choices opens where its step is done or open.
    fn open(&mut self, s: Step) -> bool {
        if !self.steps_list().contains(&s) || !(self.done[s.index()] || self.at == s) {
            return false;
        }
        if self.at != s {
            self.at = s;
            self.problem = None;
        }
        true
    }

    fn own(&mut self, m: Own, _cx: &Ctx<'_>) -> FlowFx<Restore> {
        match m {
            Own::Kind(i) => self.choose_kind(i),
            Own::MoreKinds => self.more_kinds = true,
            Own::Signatures(by) => self.step_signatures(by),
            Own::Keys(by) => self.step_keys(by),
            Own::Seeds => self.seeds_alone(),
            Own::SlotWords => {
                self.problem = None;
                return self.open_slot(None);
            }
            Own::SlotForm(code) => {
                self.problem = None;
                self.slot_forms = false;
                return self.open_slot(Some(code));
            }
            Own::SlotForms => self.slot_forms = !self.slot_forms,
            Own::Took(fp) => self.took(fp),
        }
        FlowFx::<Restore>::none()
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Restore> {
        // A key removed from the session is no seed Restore holds: its slot is open again.
        if let Notice::Shared(Changed::Session(session::Changed::KeyGone(_))) = n {
            let keys = cx.view.session.keys();
            self.taken.retain(|fp| keys.position_of(fp.0).is_some());
        }
        FlowFx::<Restore>::none()
    }

    /// The page is left: the flow holds nothing secret (the words go to the keys area at once).
    fn left(&mut self) {}

    fn refuses(&self, _m: &Own, _view: &View<'_>) -> Option<Refusal> {
        None
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}
