use faraday_kernel::session::{self, Hold};
use faraday_kernel::shared::Changed;
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, FlowMsg, KeyId, Loss,
    Notice, Onward, Public, StepFlow, Steps, View,
};
use faraday_key_making::{Finished, LockRefusal, Press as Making, QuizState, Sim};

use crate::start::Start;
use crate::state::Ended;
use crate::state::Shows;
use crate::steps::{Answer, Dice, Step};
use crate::why::Why;
use crate::{KeyGen, Out, Own, Press};

/// What Cancel in Make a key loses.
const ENTRIES: Loss = Loss::new("keygen.entries", |s| s.flow_loss_keygen_entries);

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// Next on Start before a choice is made.
    NoStart,
    /// A choice on Start that this flow does not offer.
    NotOffered,
    /// Done with the entries while some are still to come: how many are in and how many needed.
    EntriesShort {
        /// How many entries are in.
        have: usize,
        /// How many entries are needed.
        need: usize,
    },
    /// Lock in refused, and why.
    Lock(LockRefusal),
    /// Done with the quiz before every word was answered or the person skipped.
    QuizOpen,
    /// Next on Randomness with the mix chosen and what it needs missing: two sources or more,
    /// dice or this device among them.
    Mix(faraday_key_making::Note),
    /// Practice deals no SLIP-39 shares: no sample stands in for a set (MODES §7).
    Practice,
}

impl KeyGen {
    /// A step's place among the cards of the key being made.
    fn position(&self, s: Step) -> usize {
        self.order().iter().position(|m| *m == s).unwrap_or(0)
    }

    /// SLIP-39 shares in Practice: their sources and their deal are refused (`main`'s
    /// `demo_refuses`).
    pub(crate) fn no_shares(&self, view: &View<'_>) -> bool {
        self.making.shares() && view.mode.practice
    }

    /// Whether the step's answer stands.
    fn answered(&self, s: Step) -> bool {
        match s {
            // Nothing stands on the cards any more, and every one of them was answered.
            _ if self.ended.is_some() => s != Step::Made,
            Step::Start => self.start.is_some(),
            Step::Length => self.passed.length,
            Step::Source => self.passed.source && self.making.mix_refusal().is_none(),
            Step::Enter => self.making.made(),
            Step::Check => self.passed.check && self.making.made(),
            Step::Key => self.making.locked(),
            Step::Words => self.passed.words,
            Step::Quiz => self.making.backed_up(),
            // The result is the end: nothing is answered on it.
            Step::Made => false,
        }
    }

    /// What Your choices reads of the making, on the cards before the result.
    fn making_counts(&self) -> Ended {
        Ended {
            entered: self.making.progress(),
            dice: match self.making.simulated() {
                Sim::No => Dice::Yours,
                Sim::Some => Dice::Both,
                Sim::All => Dice::Simulated,
            },
            cautions: u8::try_from(self.making.cautions().len()).unwrap_or(u8::MAX),
            shares: self
                .making
                .share_at()
                .map(|(_, n)| u8::try_from(n).unwrap_or(u8::MAX)),
            skipped: self.making.skipped(),
        }
    }

    /// The result card opens: every secret of the making goes (`main`'s `keygen_done`), and the
    /// counts Your choices reads stay.
    fn end(&mut self) {
        self.ended = Some(self.making_counts());
        self.making.finish();
        self.reveal.hide();
        self.at = Step::Made;
    }

    /// Moves on from Start with the choice made.
    fn start_next(&mut self, start: Start) -> FlowFx<KeyGen> {
        match start {
            Start::Make(form @ (faraday_forms::Form::Words | faraday_forms::Form::Slip39)) => {
                let shares = form == faraday_forms::Form::Slip39;
                if self.making.shares() != shares {
                    self.making.set_shares(shares);
                    self.passed = crate::state::Passed::default();
                    // The key the session refused went with the form it was made in.
                    self.failed = None;
                }
                self.at = Step::Length;
                FlowFx::<KeyGen>::none()
            }
            Start::Make(faraday_forms::Form::Codex32) => FlowFx::<KeyGen>::none().out(Out::Codex32),
            Start::Type(form) => FlowFx::<KeyGen>::none().out(Out::AddKey(form.code())),
            Start::Scan => FlowFx::<KeyGen>::none().out(Out::Scan(faraday_kernel::ScanFor::Key)),
            Start::Make(_) => FlowFx::<KeyGen>::none(),
        }
    }

    /// Lock in: adds the key the words make, once the gate is met. The step moves on when the
    /// session answers.
    fn lock_in(&mut self, cx: &Ctx<'_>) -> FlowFx<KeyGen> {
        if StepFlow::refuses(self, &Own::Press(Press::Lock), &cx.view).is_some() || self.adding {
            return FlowFx::<KeyGen>::none();
        }
        // In Practice the sample stands in for the key made (MODES §7).
        let handout = self.handout(&cx.view);
        let add = match &handout {
            Some(h) => Some(Self::handout_key(h)),
            None => faraday_key_making::add_key(&self.making),
        };
        let Some(add) = add else {
            return FlowFx::<KeyGen>::none();
        };
        self.handed = handout;
        self.adding = true;
        self.failed = None;
        FlowFx::<KeyGen>::none().change(add, false, |_, done| FlowMsg::Own(Own::Added(done)))
    }

    /// A key typed on the Entries step goes to the press a tapped entry sends, so its checks are
    /// the same, and takes the keys `main`'s typing box took for each source: Backspace takes the
    /// last entry back; dice take a digit as a roll (the making refuses a 0, a 7 and a face the
    /// procedure does not take) and, read as flips, H and T; coins H, T, 1 and 0; hex a hex digit;
    /// cards a rank, then a suit letter. Anything else is not the entries'.
    fn typed(&mut self, key: faraday_port::event::Key, cx: &Ctx<'_>) -> FlowFx<KeyGen> {
        match faraday_key_making::press_of_key(&self.making, key) {
            Some(press) => self.making_msg(faraday_key_making::Msg::Press(press), cx),
            None => FlowFx::<KeyGen>::none(),
        }
    }

    /// The shares read back, or the quiz skipped: adds the key they are of.
    fn add_shares(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<KeyGen>, Refusal> {
        if self.adding || self.making.locked() {
            return Ok(FlowFx::<KeyGen>::none());
        }
        if let Some(why) = faraday_key_making::lock_refusal(&self.making, &cx.view) {
            return Err(Refusal::Lock(why));
        }
        let Some(add) = faraday_key_making::add_key(&self.making) else {
            return Ok(FlowFx::<KeyGen>::none());
        };
        self.adding = true;
        self.failed = None;
        Ok(FlowFx::<KeyGen>::none().change(add, false, |_, done| FlowMsg::Own(Own::Added(done))))
    }

    /// What the reveal opens on this step: the words made, on Key and Words, where they stand
    /// behind the eye (`words_behind_eye`: the generator's). The working on Entries has no eye,
    /// and nor have the words of a key made from entries on the screen: its rolls are drawn.
    fn revealable(&self) -> Option<Shows> {
        match self.at {
            Step::Key | Step::Words if self.making.made() && self.making.words_behind_eye() => {
                Some(Shows::Words)
            }
            _ => None,
        }
    }

    /// The step the entries lead to: the words, or for shares the check of the entries.
    fn after_entries(&self) -> Step {
        if self.making.shares() {
            Step::Check
        } else {
            Step::Key
        }
    }

    /// A message of the making, on the step that takes it.
    fn making_msg(&mut self, msg: faraday_key_making::Msg, cx: &Ctx<'_>) -> FlowFx<KeyGen> {
        use faraday_key_making::Msg as M;
        let takes = match &msg {
            M::Press(p) => match p {
                Making::Words(_) | Making::Needed(_) | Making::Dealt(_) => self.at == Step::Length,
                Making::Share(_) => self.at == Step::Words,
                Making::Way(_) | Making::Member(_) => self.at == Step::Source,
                Making::Roll(_)
                | Making::Flip(_)
                | Making::DieFlip(_)
                | Making::Rank(_)
                | Making::Suit(_)
                | Making::Hex(_)
                | Making::Undo
                | Making::Clear
                | Making::Finish
                | Making::Typing(_)
                | Making::WordsPage(_)
                | Making::Guide
                | Making::Roller(_)
                | Making::Count(_)
                | Making::Draw => self.at == Step::Enter,
                // Roll again, beside the cautions.
                Making::Again => matches!(self.at, Step::Enter | Step::Check),
                // A word of the key opens in the list at once: the working has no eye.
                Making::List(Some(_)) => self.at == Step::Enter,
                Making::List(None) => true,
                Making::Show => matches!(self.at, Step::Key | Step::Words),
                Making::Pick(_)
                | Making::Answer
                | Making::Retry
                | Making::Skip
                | Making::SkipNot => self.at == Step::Quiz,
            },
            // New key asks no passphrase.
            M::Pass(_) => false,
            M::Drawn(_) => self.at == Step::Enter,
            // Back may have left the step that asked.
            M::Split(_) | M::QuizSeed(_) | M::Rolled(_) => true,
        };
        if !takes {
            return FlowFx::<KeyGen>::none();
        }
        // The words show only once the device check has
        // answered this press's own ask; Show while they show hides them. The making's own Show
        // is never pressed here: the reveal part alone says whether the words show.
        if let M::Press(Making::Show) = &msg {
            let Some(shows) = self.revealable() else {
                return FlowFx::<KeyGen>::none();
            };
            // The list open at a word closes with the words it shows.
            self.making.list(None);
            // A press while an ask waits asks again under a fresh gate, replacing it: the Devices
            // sheet's Cancel drops a request without an answer (06 §7).
            return match self.reveal.press(shows) {
                Some(gate) => FlowFx::<KeyGen>::none().out(Out::Reveal(gate)),
                None => FlowFx::<KeyGen>::none(),
            };
        }
        // The strip's info button: the Guide opens at the step's own section.
        if let M::Press(Making::Guide) = &msg {
            let key = self.guide_part(self.at).unwrap_or("keygen");
            return FlowFx::<KeyGen>::none().out(Out::Guide(key));
        }
        // Another share opens hidden (F104), and so do the words of a key whose shape changed.
        if let M::Press(Making::Share(_)) = &msg {
            self.reveal.hide();
        }
        let shape = (self.making.words(), self.making.split());
        let before = self.making.words();
        let made = self.making.made();
        let words = match &msg {
            // A share's length is one value among three: Continue takes them (F103).
            M::Press(Making::Words(n))
                if !self.making.shares() && self.making.counts().contains(n) =>
            {
                Some(*n)
            }
            _ => None,
        };
        let seeding = matches!(&msg, M::QuizSeed(_));
        let finishing = matches!(&msg, M::Press(Making::Finish));
        let split = matches!(&msg, M::Split(_));
        let again = matches!(&msg, M::Press(Making::Again));
        let source =
            matches!(&msg, M::Press(Making::Way(i)) if faraday_key_making::Way::at(*i).is_some());
        let fx = faraday_key_making::update(&mut self.making, msg, cx)
            .lift(|m| FlowMsg::Own(Own::Making(m)), |never| match never {});
        if self.making.shares() && shape != (self.making.words(), self.making.split()) {
            self.passed = crate::state::Passed::default();
        }
        if made && !self.making.made() {
            // What the check and the writing down were of is gone: other words or shares come.
            self.passed.check = false;
            self.passed.words = false;
            // And so is the key the session refused.
            self.failed = None;
        }
        if let Some(n) = words {
            // A press on a count moves on, the one already chosen too (F103); a different count
            // starts the later answers over and keeps Source.
            if usize::from(n) != before {
                self.passed.words = false;
            }
            self.passed.length = true;
            self.at = Step::Source;
        }
        if seeding && self.making.quiz_stands().is_none() {
            // No randomness for the order: no quiz begins, on whichever step the failure
            // arrives (Back may have left Quiz); Next on Words asks again.
            self.passed.words = false;
            if self.at == Step::Quiz {
                self.at = Step::Words;
            }
        }
        if source && self.making.way() == faraday_key_making::Way::Mix {
            // The mix stays on its card until its sources are picked: Next moves on.
            self.passed.source = false;
        } else if source {
            // A press on an option moves on, the one already chosen too (F103), as `main`'s
            // Randomness card does; the entries of another option were cleared by the choice.
            self.passed.source = true;
            self.at = Step::Enter;
        }
        if again {
            self.passed.check = false;
            self.at = Step::Enter;
        }
        if (finishing || split) && self.making.made() && self.at == Step::Enter {
            self.at = self.after_entries();
        }
        fx
    }
}

impl StepFlow for KeyGen {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: self.order().to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Guide; on Entries the dice's own where the entries are dice
    /// or flips, which "How dice make your words" explains.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        use faraday_key_making::Way;
        Some(match s {
            Step::Start => "keygen.start",
            Step::Length => "keygen.length",
            Step::Source => "keygen.source",
            Step::Enter => match self.making.pad_way() {
                Way::DiceWords
                | Way::DiceHashed
                | Way::DiceSixAsZero
                | Way::DiceFlips
                | Way::Coins => "keygen.dice",
                _ => "keygen.enter",
            },
            Step::Check => "keygen.check",
            Step::Key => "keygen.key",
            Step::Words => "keygen.words",
            Step::Quiz | Step::Made => "keygen.quiz",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        if !self.answered(s) {
            return None;
        }
        let counts = || self.ended.unwrap_or_else(|| self.making_counts());
        Some(match s {
            Step::Start => Answer::Start(self.start?.index()),
            Step::Length => {
                let words = u8::try_from(self.making.words()).unwrap_or(24);
                match self.making.split() {
                    Some((needed, dealt)) => Answer::Split(needed, dealt, words),
                    None => Answer::Length(words),
                }
            }
            Step::Source => Answer::Source(self.making.way().index()),
            Step::Enter => {
                let counts = counts();
                let (have, need) = counts.entered;
                Answer::Entered {
                    have,
                    need,
                    dice: counts.dice,
                }
            }
            Step::Check => Answer::Cautions(counts().cautions),
            Step::Key => Answer::Key,
            Step::Words => match counts().shares {
                Some(n) => Answer::Shares(n),
                None => Answer::Words,
            },
            Step::Quiz => Answer::Quiz {
                skipped: counts().skipped,
            },
            Step::Made => return None,
        })
    }

    /// After Lock in Back may open the step after Key and never one before; on the result card
    /// none opens.
    fn back_stop(&self) -> Option<Step> {
        if self.ended.is_some() {
            return Some(Step::Quiz);
        }
        self.making.locked().then_some(self.adds_at())
    }

    fn running(&self) -> bool {
        self.adding
            || self.making.device_asked()
            || self.making.split_asked()
            || self.making.die_rolling()
    }

    fn begun(&self) -> bool {
        self.start.is_some() || self.making.entered_any()
    }

    fn cancel(&self) -> CancelOffer {
        if self.making.entered_any() && !self.making.locked() {
            CancelOffer::Ask(ENTRIES)
        } else {
            CancelOffer::Now
        }
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (KeyGen, FlowFx<KeyGen>) {
        (KeyGen::new(), FlowFx::<KeyGen>::none())
    }

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        let making = &self.making;
        match self.at {
            Step::Source | Step::Enter if self.no_shares(view) => {
                Onward::Refused(Refusal::Practice)
            }
            // The shares' length is three values: Continue takes them (F103).
            Step::Length if making.shares() => Onward::Ready,
            Step::Check => Onward::Ready,
            // The foot button appears with the last entry (FLOWS: Make a new key, Enter).
            // Nothing is pressed while the split's bytes, or a quiz's order's, are awaited.
            Step::Enter if making.split_asked() => Onward::Hidden,
            Step::Quiz if making.order_asked() => Onward::Hidden,
            Step::Enter if making.made() || making.ready() || making.split_waits() => Onward::Ready,
            Step::Enter => Onward::Hidden,
            // A share's card goes on to the next share, the last one's to the quiz.
            Step::Words => Onward::Ready,
            // The mix has no press of its own that moves on: Next does, once it is enough.
            Step::Source => match making.mix_refusal() {
                Some(note) => Onward::Refused(Refusal::Mix(note)),
                None if making.way() == faraday_key_making::Way::Mix => Onward::Ready,
                None => Onward::Hidden,
            },
            // Done stands once the quiz is skipped or passed; before it the same button answers
            // the word asked, and Ask again stands where the answer was wrong.
            Step::Quiz => match making.quiz_stands() {
                // Passed, and a share's passed whose next quiz waits for its order's bytes.
                Some((state, _)) if making.skipped() || state == QuizState::Passed => Onward::Ready,
                Some((QuizState::Wrong, _)) => Onward::Hidden,
                Some((_, true)) => Onward::Ready,
                Some(_) => Onward::Refused(Refusal::QuizOpen),
                None => Onward::Hidden,
            },
            // Done, once the quiz is passed or skipped.
            Step::Made => Onward::Ready,
            Step::Start | Step::Length | Step::Key => Onward::Hidden,
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<KeyGen>, Refusal> {
        // Words so far's page is Entries' own: a move off the step closes it.
        self.making.set_words_page(false);
        if matches!(self.at, Step::Source | Step::Enter) && self.no_shares(&cx.view) {
            return Err(Refusal::Practice);
        }
        match self.at {
            Step::Start => {
                let start = self.start.ok_or(Refusal::NoStart)?;
                if !self.starts().contains(&start) {
                    return Err(Refusal::NotOffered);
                }
                Ok(self.start_next(start))
            }
            // Only a press on a count moves on from Length (`main`'s Next did nothing here).
            // The shares' Continue takes the length and the split.
            Step::Length => {
                if self.making.shares() {
                    self.passed.length = true;
                    self.at = Step::Source;
                }
                Ok(FlowFx::<KeyGen>::none())
            }
            Step::Source => {
                if let Some(note) = self.making.mix_refusal() {
                    return Err(Refusal::Mix(note));
                }
                self.passed.source = true;
                self.at = Step::Enter;
                Ok(FlowFx::<KeyGen>::none())
            }
            Step::Enter => {
                match self.making.finish_entry(&cx.view) {
                    // A mix's source is taken and the next is entered here; with a stick in
                    // nothing is made and the step stays.
                    Finished::Next | Finished::Stick => {}
                    Finished::Made => self.at = self.after_entries(),
                    // The split's bytes are asked for; the shares dealt with them move on.
                    Finished::Deal => {
                        return Ok(faraday_key_making::deal(&mut self.making)
                            .lift(|m| FlowMsg::Own(Own::Making(m)), |never| match never {}));
                    }
                    Finished::Short => {
                        let (have, need) = self.making.progress();
                        return Err(Refusal::EntriesShort { have, need });
                    }
                }
                Ok(FlowFx::<KeyGen>::none())
            }
            Step::Check => {
                self.passed.check = true;
                self.at = Step::Words;
                Ok(FlowFx::<KeyGen>::none())
            }
            Step::Key if self.making.locked() => {
                self.at = Step::Words;
                Ok(FlowFx::<KeyGen>::none())
            }
            Step::Key => {
                // Continue here is the Lock in press, by its one gate: Practice's sample too.
                if let Some(why) = StepFlow::refuses(self, &Own::Press(Press::Lock), &cx.view) {
                    return Err(why);
                }
                Ok(self.lock_in(cx))
            }
            Step::Words => {
                if self.making.share_at().is_some_and(|(at, of)| at + 1 < of) {
                    return Ok(
                        self.making_msg(faraday_key_making::Msg::Press(Making::Share(1)), cx)
                    );
                }
                self.passed.words = true;
                self.at = Step::Quiz;
                // The quiz begins once, with the order the session's randomness gives.
                if self.making.quiz_stands().is_some() {
                    return Ok(FlowFx::<KeyGen>::none());
                }
                // The words go behind their eye while the quiz asks them.
                self.reveal.hide();
                Ok(faraday_key_making::ask_order(&mut self.making)
                    .lift(|m| FlowMsg::Own(Own::Making(m)), |never| match never {}))
            }
            Step::Quiz => {
                // A share is passed and the next one's order had no bytes: they are asked again.
                if self.making.next_share_waits() && !self.making.skipped() {
                    return Ok(faraday_key_making::ask_order(&mut self.making)
                        .lift(|m| FlowMsg::Own(Own::Making(m)), |never| match never {}));
                }
                if !self.making.backed_up() {
                    // Not yet done: Continue answers the word asked.
                    let picked = self.making.quiz_stands().is_some_and(|(_, picked)| picked);
                    if !picked {
                        return Err(Refusal::QuizOpen);
                    }
                    return Ok(self.making_msg(faraday_key_making::Msg::Press(Making::Answer), cx));
                }
                if self.making.shares() && !self.making.locked() {
                    return self.add_shares(cx);
                }
                // The quiz is done: the result card shows what was made.
                self.end();
                Ok(FlowFx::<KeyGen>::none())
            }
            // Done: the key stays in the session; what the flow held of it goes, so New key
            // opened again begins at its first step.
            Step::Made => {
                self.discard();
                Ok(FlowFx::<KeyGen>::none().out(Out::Leave(Ending::Finished)))
            }
        }
    }

    fn back(&mut self) -> Back {
        self.making.set_words_page(false);
        match self
            .position(self.at)
            .checked_sub(1)
            .and_then(|n| self.order().get(n))
        {
            None => Back::Leave,
            Some(s) => {
                self.at = *s;
                Back::Stepped
            }
        }
    }

    fn open(&mut self, s: Step) -> bool {
        if self.running() {
            return false;
        }
        // Every earlier step is answered, and after Lock in none up to Key opens.
        let order = self.order();
        let at = self.position(s);
        let earlier = order.iter().take(at).all(|e| self.answered(*e));
        let behind = self.making.locked() && at <= self.position(self.adds_at());
        if !order.contains(&s) || !earlier || behind || self.ended.is_some() {
            return false;
        }
        self.making.set_words_page(false);
        self.at = s;
        true
    }

    /// Another, or New key opened for a codex32 slot, begins New key afresh: the pane starts at
    /// the top.
    fn begins(m: &Own) -> bool {
        matches!(
            m,
            Own::Press(Press::Another) | Own::Codex32Slot(true) | Own::Shares
        )
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<KeyGen> {
        match m {
            Own::Press(Press::Start(i)) => {
                let Some(start) = Start::at(i) else {
                    return FlowFx::<KeyGen>::none();
                };
                if self.at != Step::Start || !self.starts().contains(&start) {
                    return FlowFx::<KeyGen>::none();
                }
                // A choice moves on, and so does a press on the one already chosen (F103).
                // Codex32 leaves for its own flow and answers nothing here: Length stays shut.
                if start != Start::Make(faraday_forms::Form::Codex32) {
                    self.start = Some(start);
                }
                self.start_next(start)
            }
            Own::Press(Press::Others) => {
                self.others_open = !self.others_open;
                FlowFx::<KeyGen>::none()
            }
            // After a wrong answer: the words, or the share the quiz asks, hidden until shown.
            Own::Press(Press::Review) => {
                if self.at == Step::Quiz {
                    self.reveal.hide();
                    self.making.turn_to_quizzed();
                    self.at = Step::Words;
                }
                FlowFx::<KeyGen>::none()
            }
            Own::Press(Press::Lock) => {
                if self.at == Step::Key {
                    self.lock_in(cx)
                } else {
                    FlowFx::<KeyGen>::none()
                }
            }
            // The result card's next steps: a wallet with the key made, or another key.
            // The key stays in the session; New key is done with it, so a New key opened later
            // begins on Start.
            Own::Press(Press::Wallet) => match self.key.and_then(|key| cx.view.session.key(key)) {
                Some(k) if self.at == Step::Made => {
                    let out = Out::MakeWallet(k.fingerprint.0);
                    self.discard();
                    FlowFx::<KeyGen>::none().out(out)
                }
                _ => FlowFx::<KeyGen>::none(),
            },
            Own::Press(Press::Another) => {
                if self.at == Step::Made {
                    self.discard();
                }
                FlowFx::<KeyGen>::none()
            }
            // The presses of the making are made into its messages by `From<Press>`.
            Own::Press(Press::Making(p)) => self.making_msg(faraday_key_making::Msg::Press(p), cx),
            Own::Press(Press::EntryKey(t)) => self.typed(t.key, cx),
            Own::Making(msg) => self.making_msg(msg, cx),
            Own::Key(key) => self.typed(key, cx),
            Own::Added(Ok(key)) => self.added(key),
            Own::Added(Err(why)) => {
                self.adding = false;
                self.handed = None;
                self.failed = Some(Why::of(&why));
                FlowFx::<KeyGen>::none()
            }
            Own::Held => FlowFx::<KeyGen>::none(),
            Own::Shares => {
                let start = Start::Make(faraday_forms::Form::Slip39);
                if self.adding {
                    return FlowFx::<KeyGen>::none();
                }
                self.discard();
                self.start = Some(start);
                self.others_open = true;
                self.start_next(start)
            }
            Own::Codex32Slot(on) => {
                // The flow begins again for the slot (or for itself), as `main`'s New key opened
                // for a slot ended the flow open first; a key awaited stays.
                if on || self.codex32_slot {
                    self.discard();
                }
                self.codex32_slot = on;
                self.held_offered = on;
                self.start = on.then_some(Start::Make(faraday_forms::Form::Codex32));
                FlowFx::<KeyGen>::none()
            }
            // The words open only on Key and Words, made:
            // an answer on another step opens nothing.
            Own::Reveal(a) => {
                if let Some(opened) = self.reveal.answer(a)
                    && self.revealable() != Some(opened)
                {
                    self.reveal.hide();
                }
                FlowFx::<KeyGen>::none()
            }
        }
    }

    /// A page left keeps the words and entries until a lock (A13); the words' ask is dropped, so
    /// an answer after Left opens nothing, and the reveal's count of asks goes on, so a late
    /// answer is never taken for a later ask's. A key that comes or goes takes the session's refusal
    /// with it, which was said beside the keys loaded then.
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<KeyGen> {
        match n {
            // The computer's die tumbles and lands as time goes on.
            Notice::Facts(FactsChanged::Time) => {
                return faraday_key_making::tick(&mut self.making, cx)
                    .lift(|m| FlowMsg::Own(Own::Making(m)), |never| match never {});
            }
            Notice::Left => self.reveal.forget(),
            Notice::Shared(Changed::Session(
                session::Changed::KeyCame(_) | session::Changed::KeyGone(_),
            )) => self.failed = None,
            Notice::Hide | Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => {}
        }
        FlowFx::<KeyGen>::none()
    }

    /// The person ended the flow: the words and entries go, unless the session's answer to the
    /// key is still awaited. The words' ask is dropped either way.
    fn discard(&mut self) {
        self.reveal.forget();
        if !self.adding {
            let reveal = self.reveal.take_forgotten();
            *self = KeyGen {
                reveal,
                ..KeyGen::new()
            };
        }
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Press(Press::Start(i)) => {
                let start = Start::at(*i)?;
                (!self.starts().contains(&start)).then_some(Refusal::NotOffered)
            }
            Own::Press(Press::Lock) if self.at == Step::Key => {
                match faraday_key_making::lock_refusal(&self.making, view) {
                    // A sample stands in for the key made: the refusal is Practice's own only
                    // where every sample of the length is loaded; the self-test and a stick
                    // refuse as they do outside it.
                    Some(LockRefusal::Practice) if self.handout(view).is_some() => {
                        if !matches!(view.facts.selftest, faraday_kernel::SelfTest::Passed) {
                            Some(Refusal::Lock(LockRefusal::SelfTest))
                        } else if view.facts.stick_in() {
                            Some(Refusal::Lock(LockRefusal::Stick))
                        } else {
                            None
                        }
                    }
                    r => r.map(Refusal::Lock),
                }
            }
            Own::Press(Press::Making(p)) | Own::Making(faraday_key_making::Msg::Press(p))
                if self.no_shares(view)
                    && matches!(p, Making::Way(_) | Making::Member(_) | Making::Finish) =>
            {
                Some(Refusal::Practice)
            }
            Own::Press(_)
            | Own::Making(_)
            | Own::Key(_)
            | Own::Added(_)
            | Own::Held
            | Own::Codex32Slot(_)
            | Own::Shares
            | Own::Reveal(_) => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        AtLock::at_lock(&mut self.making);
        self.reveal.forget();
        Ending::Cancelled
    }
}

impl KeyGen {
    /// The session added the key: it is held until its backup is done (made here) and the flow
    /// moves on by itself (F103).
    fn added(&mut self, key: KeyId) -> FlowFx<KeyGen> {
        self.adding = false;
        self.key = Some(key);
        // Shares were read back by the quiz before the key was added: only a quiz skipped leaves it
        // waiting, until a quorum of them is typed back in Add a key.
        let checked = self.making.shares() && self.making.quiz_passed();
        self.making.lock();
        if self.making.shares() {
            self.end();
            if checked {
                return FlowFx::<KeyGen>::none();
            }
        }
        if self.at == Step::Key {
            self.at = Step::Words;
        }
        FlowFx::<KeyGen>::none().change(Hold(key), false, |_, ()| FlowMsg::Own(Own::Held))
    }
}
