use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FlowFx, Notice, Public, StepFlow, Steps, View, Width,
};
use faraday_plan::Answers;
use faraday_plan::sets;
use faraday_plan::xor::Xor;

use crate::checklist::Title;
use crate::state::Stage;
use crate::{BackUp, Out, Own, Page};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// The plan: its questions and the board come with their port; Make the checklist ends it.
    Plan,
    /// The checklist, with its items under it.
    Checklist,
    /// The card of the item that is open.
    Item,
}

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// The wallet is not loaded.
    NoWallet,
    /// The item is not on the checklist.
    NotListed,
    /// The item waits for the one before it that is not done.
    Waits(Title),
    /// On, from an item that is not done.
    NotDone,
    /// Done, with items left.
    ItemsLeft,
    /// A key of the plan is kept nowhere: the line says which (`faraday-plan`'s own words).
    KeptNowhere(faraday_text::Text),
    /// A vault of the plan holds no seed.
    EmptyVault,
    /// The key has a set of Seed XOR parts and the plan has no old set it could keep, or no
    /// room for another: new parts are not made until some old parts are destroyed.
    NoMoreOldParts,
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub struct Answer {
    /// Items done on the checklist.
    pub done: usize,
    /// Items on the checklist.
    pub of: usize,
}

impl StepFlow for BackUp {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: vec![Step::Plan, Step::Checklist, Step::Item],
            known: false,
        }
    }

    fn at(&self) -> Step {
        match (self.stage(), self.open_row()) {
            (Stage::Plan, _) => Step::Plan,
            (Stage::Checklist, None) => Step::Checklist,
            (Stage::Checklist, Some(_)) => Step::Item,
        }
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        match s {
            Step::Checklist if self.stage() == Stage::Checklist => Some(Answer {
                done: self.rows().iter().filter(|r| r.done).count(),
                of: self.rows().len(),
            }),
            Step::Plan | Step::Checklist | Step::Item => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.wallet().is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::NotOffered
    }

    fn width(&self, s: Step) -> Width {
        match s {
            Step::Plan | Step::Checklist | Step::Item => Width::Column,
        }
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (BackUp, FlowFx<BackUp>) {
        (BackUp::new(), FlowFx::<BackUp>::none())
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        match (self.stage(), self.open_row()) {
            (Stage::Plan, _) => self.make_checklist(cx),
            (Stage::Checklist, Some(n)) => {
                self.next(n)?;
                Ok(FlowFx::<BackUp>::none())
            }
            (Stage::Checklist, None) if self.all_done() => {
                Ok(FlowFx::<BackUp>::none().out(Out::Leave(Ending::Finished)))
            }
            (Stage::Checklist, None) => Err(Refusal::ItemsLeft),
        }
    }

    fn back(&mut self) -> Back {
        if self.open_row().is_some() {
            self.set_open(None);
            return Back::Stepped;
        }
        Back::Leave
    }

    fn open(&mut self, s: Step) -> bool {
        match s {
            Step::Plan => {
                self.set_stage(Stage::Plan);
                true
            }
            Step::Checklist if self.stage() == Stage::Checklist => {
                self.set_open(None);
                true
            }
            Step::Checklist | Step::Item => false,
        }
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        match m {
            Own::Begin { wallet, from } => {
                if self.begin(wallet, from, cx) {
                    FlowFx::<BackUp>::none().out(Out::Open(Page::Backup))
                } else {
                    FlowFx::<BackUp>::none()
                }
            }
            Own::Checklist => match self.make_checklist(cx) {
                Ok(fx) => fx,
                Err(_) => FlowFx::<BackUp>::none(),
            },
            Own::Open(n) => {
                if self.reachable(n) {
                    self.set_open(Some(n));
                }
                FlowFx::<BackUp>::none()
            }
            Own::Next(n) => {
                if self.next(n).is_err() {
                    return FlowFx::<BackUp>::none();
                }
                FlowFx::<BackUp>::none()
            }
            Own::Shown => {
                self.marks_mut().shown = true;
                self.remark();
                FlowFx::<BackUp>::none()
            }
            Own::Copied { seed } => {
                let marks = self.marks_mut();
                if !marks.copied.contains(&seed) {
                    marks.copied.push(seed);
                }
                self.remark();
                FlowFx::<BackUp>::none()
            }
            Own::Phrased { seed } => {
                let marks = self.marks_mut();
                if !marks.phrased.contains(&seed) {
                    marks.phrased.push(seed);
                }
                self.remark();
                FlowFx::<BackUp>::none()
            }
            Own::PartChecked { seed, part } => {
                let marks = self.marks_mut();
                if !marks.parts.contains(&(seed, part)) {
                    marks.parts.push((seed, part));
                }
                self.remark();
                FlowFx::<BackUp>::none()
            }
            Own::PartsMade { seed, parts } => {
                self.parts_made(seed, parts, cx);
                FlowFx::<BackUp>::none()
            }
        }
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        match n {
            Notice::Shared(Changed::Session(changed)) => match changed {
                session::Changed::KeyCame(_)
                | session::Changed::KeyGone(_)
                | session::Changed::HeldReleased(_) => {
                    if self.begun() && !self.keys_changed(cx) {
                        self.end();
                        return FlowFx::<BackUp>::none().out(Out::Leave(Ending::Left));
                    }
                    FlowFx::<BackUp>::none()
                }
                session::Changed::WalletGone(id) if self.wallet() == Some(*id) => {
                    self.end();
                    FlowFx::<BackUp>::none().out(Out::Leave(Ending::Left))
                }
                session::Changed::WalletCame(_)
                | session::Changed::WalletGone(_)
                | session::Changed::FileCame(_)
                | session::Changed::FileGone(_)
                | session::Changed::Network(_) => FlowFx::<BackUp>::none(),
            },
            Notice::Shared(Changed::Vaults(_) | Changed::Settings(_)) => FlowFx::<BackUp>::none(),
            Notice::Left | Notice::Hide | Notice::Facts(_) | Notice::LockStopped => {
                FlowFx::<BackUp>::none()
            }
        }
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Begin { wallet, .. } => view
                .session
                .wallet(*wallet)
                .is_none()
                .then_some(Refusal::NoWallet),
            Own::Checklist => self.checklist_refusal(),
            Own::Open(n) => self.open_refusal(*n),
            Own::Next(n) => self.next_refusal(*n),
            Own::PartsMade { seed, parts } => self.parts_refusal(*seed, parts, view),
            Own::Shown | Own::Copied { .. } | Own::Phrased { .. } | Own::PartChecked { .. } => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.end();
        Ending::Cancelled
    }
}

impl BackUp {
    /// Why the plan is not made into the checklist: a key kept nowhere or a vault with no seed.
    pub(crate) fn checklist_refusal(&self) -> Option<Refusal> {
        let mapped = self.mapped()?;
        let seeds: Vec<usize> = (0..self.shape().seeds.len()).collect();
        if let Some(line) = faraday_plan::kept_nowhere_on(self.shape(), mapped, &seeds) {
            return Some(Refusal::KeptNowhere(line));
        }
        self.answers().empty_vault().map(|_| Refusal::EmptyVault)
    }

    fn make_checklist(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if let Some(refusal) = self.checklist_refusal() {
            return Err(refusal);
        }
        self.set_stage(Stage::Checklist);
        Ok(FlowFx::<BackUp>::none())
    }

    /// Why row `n` does not open: it is not on the checklist, or an item before it is not done.
    fn open_refusal(&self, n: usize) -> Option<Refusal> {
        if n >= self.rows().len() {
            return Some(Refusal::NotListed);
        }
        if self.reachable(n) {
            return None;
        }
        let first = self.waiting()?;
        Some(Refusal::Waits(self.rows()[first].title.clone()))
    }

    /// Why row `n` is not left for the next: an item needs to be done first, but the templates
    /// and the envelopes are settled by the step itself.
    pub(crate) fn next_refusal(&self, n: usize) -> Option<Refusal> {
        let row = self.rows().get(n)?;
        let settled = matches!(
            row.item,
            faraday_plan::Item::Templates | faraday_plan::Item::Envelopes
        );
        (!row.done && !settled).then_some(Refusal::NotDone)
    }

    /// Leaves row `n`: the templates and the envelopes are done by this press, and the next
    /// item not done opens; any other item is done already and the one after it opens.
    fn next(&mut self, n: usize) -> Result<(), Refusal> {
        if let Some(refusal) = self.next_refusal(n) {
            return Err(refusal);
        }
        let settled = self.rows().get(n).map(|r| r.item);
        match settled {
            Some(faraday_plan::Item::Templates) => self.marks_mut().printed = true,
            Some(faraday_plan::Item::Envelopes) => self.marks_mut().envelopes = true,
            _ => {}
        }
        self.remark();
        let after = if matches!(
            settled,
            Some(faraday_plan::Item::Templates | faraday_plan::Item::Envelopes)
        ) {
            self.waiting()
        } else {
            Some(n + 1).filter(|&k| k < self.rows().len())
        };
        self.set_open(after.filter(|&k| self.reachable(k)));
        Ok(())
    }

    /// Why seed `seed`'s new set of parts is not taken: its key already has a set, and the plan
    /// has none of it, or could not keep it as an old set beside the new one.
    fn parts_refusal(&self, seed: usize, parts: &[[u8; 4]], view: &View<'_>) -> Option<Refusal> {
        if self.parts_of(seed) == 0 {
            // A key with no set takes its first one.
            let _ = view;
            return None;
        }
        let mut trial = self.answers().clone();
        let new = Xor {
            seed,
            parts: parts.to_vec(),
        };
        let had = trial.xor(seed).is_some();
        if !had || trial.make_new_parts(self.shape(), seed, new).is_none() {
            return Some(Refusal::NoMoreOldParts);
        }
        None
    }

    /// Seed `seed` is split into `parts` now: its first set joins the plan, or its set is
    /// replaced and the old one is kept where the plan can keep it. What `refuses` screened
    /// is not applied.
    fn parts_made(&mut self, seed: usize, parts: Vec<[u8; 4]>, cx: &Ctx<'_>) {
        if self.parts_refusal(seed, &parts, &cx.view).is_some() {
            return;
        }
        let new = Xor { seed, parts };
        let mut answers: Answers = self.answers().clone();
        if self.parts_of(seed) == 0 {
            let (mut xor, slip39) = self.set_facts(&cx.view);
            if let Some(slot) = xor.get_mut(seed) {
                *slot = Some(faraday_vault::xor::XorFacts {
                    parts: new.parts.clone(),
                });
            }
            sets::sync_placed(&mut answers, self.shape(), &xor, &slip39);
        } else if answers
            .make_new_parts(self.shape(), seed, new.clone())
            .is_none()
        {
            return;
        }
        // The seed's checked parts were of the set before.
        self.marks_mut().parts.retain(|&(s, _)| s != seed);
        let count = new.parts.len();
        self.set_part_count(seed, count);
        self.set_answers(answers, cx);
    }
}
