use faraday_kernel::session::TakeFile;
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, FlowMsg, Loss, Notice, Public,
    StepFlow, Steps, View, Width,
};
use faraday_keys::kef::WRITTEN_VERSIONS;

use crate::read::{Go, Read};
use crate::rules::{Code, IdChoice, Problem, sizes};
use crate::state::Slot;
use crate::{Krux, Out, Own, Press};

/// The most bytes of typed text a code holds (`faraday_kef::COMPRESS_MAX`).
pub(crate) const TEXT_MAX: usize = faraday_kef::COMPRESS_MAX;

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Open a Krux code from Files.
    Read,
    /// What the code is made of: typed text.
    Contents,
    /// The passphrase and the options.
    Make,
    /// The code made. Not reached until the session owner seals one.
    Code,
}

/// The steps as Back and Forward walk them.
pub(crate) const STEPS: [Step; 4] = [Step::Read, Step::Contents, Step::Make, Step::Code];

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// A secret press with a stick in the way.
    Stick,
    /// Next on Contents with nothing typed.
    Empty,
    /// Next on Contents with more than a code holds.
    TooLong,
    /// Next on Make with no passphrase, or two that differ.
    Passphrase,
    /// Next on Make with options the format does not take.
    Options(Problem),
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// The text typed, in bytes: never the text.
    Typed(usize),
}

fn position(s: Step) -> usize {
    STEPS.iter().position(|m| *m == s).unwrap_or(0)
}

/// A stick is in the way of a secret: one is listed, or storage is attached.
fn stick(view: &View<'_>) -> bool {
    let s = &view.facts.sticks;
    s.attached || !s.listed.is_empty()
}

impl Krux {
    /// The text typed is one a code holds.
    fn contents_ok(&self) -> bool {
        !self.text.is_empty() && self.text.bytes() <= TEXT_MAX
    }

    fn answered(&self, s: Step) -> bool {
        match s {
            Step::Read => true,
            Step::Contents => self.contents_ok(),
            Step::Make | Step::Code => false,
        }
    }

    /// Whether `slot`'s field takes a message on the step open.
    fn takes(&self, slot: Slot) -> bool {
        match slot {
            Slot::Read => {
                self.at == Step::Read
                    && self
                        .read
                        .as_ref()
                        .is_some_and(|r| r.stage() == crate::read::Stage::Ask)
            }
            Slot::Text => self.at == Step::Contents,
            Slot::Make => self.at == Step::Make,
        }
    }

    fn pass_msg(&mut self, slot: Slot, msg: faraday_pass_field::Msg, cx: &Ctx<'_>) -> FlowFx<Krux> {
        if !self.takes(slot) {
            return FlowFx::<Krux>::none();
        }
        let fx = faraday_pass_field::update(self.pass_mut(slot), msg, cx);
        match slot {
            Slot::Read => fx.lift(
                |m| FlowMsg::Own(Own::Pass(Slot::Read, m)),
                |never| match never {},
            ),
            Slot::Text => fx.lift(
                |m| FlowMsg::Own(Own::Pass(Slot::Text, m)),
                |never| match never {},
            ),
            Slot::Make => fx.lift(
                |m| FlowMsg::Own(Own::Pass(Slot::Make, m)),
                |never| match never {},
            ),
        }
    }

    /// A press on the card of the open step.
    fn press(&mut self, p: Press, cx: &Ctx<'_>) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        match p {
            Press::File(i) => {
                if self.at != Step::Read
                    || self.read.is_some()
                    || self.file.live()
                    || !cx.view.facts.may_load_keys()
                {
                    return none;
                }
                let Some(&id) = Krux::files(&cx.view).get(usize::from(i)) else {
                    return none;
                };
                self.not_code = false;
                let ticket = self.file.begin();
                none.change(TakeFile(id), ticket, |ticket, got| {
                    FlowMsg::Own(Own::Taken { ticket, got })
                })
            }
            Press::Open => {
                if self.at != Step::Read || !cx.view.facts.may_load_keys() {
                    return none;
                }
                if let Some(read) = self.read.as_mut() {
                    // The open itself is the session owner's: the ticket is held, the stage is
                    // Working until Cancel, and nothing is sent.
                    match read.open(self.read_pass.secret()) {
                        Go::Open(_) | Go::Nothing => {}
                    }
                }
                none
            }
            Press::Hex => {
                if let Some(read) = self.read.as_mut()
                    && read.stage() == crate::read::Stage::Ask
                {
                    read.hex = !read.hex;
                    read.bad_hex = false;
                }
                none
            }
            Press::CancelRead => {
                if self.at != Step::Read {
                    return none;
                }
                let stopped = self.read.as_mut().is_some_and(Read::stop);
                if !stopped {
                    self.read = None;
                    let _ = faraday_pass_field::update(
                        &mut self.read_pass,
                        faraday_pass_field::Msg::Clear,
                        cx,
                    );
                }
                none
            }
            Press::Pass(slot, p) => self.pass_msg(slot, faraday_pass_field::Msg::Press(p), cx),
            Press::Version(v) => {
                if self.at == Step::Make && WRITTEN_VERSIONS.contains(&v) {
                    self.options.version = v;
                    self.options.low &= self.options.low_offered();
                }
                none
            }
            Press::Low => {
                if self.at == Step::Make && self.options.low_offered() {
                    self.options.low = !self.options.low;
                }
                none
            }
            Press::Size(side) => {
                if self.at != Step::Make {
                    return none;
                }
                let found = sizes(&self.options, self.text.bytes())
                    .into_iter()
                    .find(|(s, _)| *s == usize::from(side));
                if let Some((_, options)) = found {
                    self.options = options;
                }
                none
            }
            Press::Id(n) => {
                if self.at == Step::Make
                    && matches!(
                        usize::from(n),
                        faraday_keys::kef::DEFAULT_ID_LEN | faraday_keys::kef::LONG_ID_LEN
                    )
                {
                    self.options.id = IdChoice::Random(usize::from(n));
                }
                none
            }
        }
    }

    /// The file asked for came: a Krux code opens a read, else the card says it is not one. An
    /// answer that is not the live ask's (after a lock, a Back or a newer press) is dropped.
    fn taken(
        &mut self,
        ticket: faraday_kernel::Ticket,
        got: Result<faraday_port::bytes::Bytes, faraday_keys::Refusal>,
    ) {
        if !self.file.take(ticket) || self.at != Step::Read || self.read.is_some() {
            return;
        }
        match got.ok().and_then(|b| Code::of(b.expose())) {
            Some(code) => {
                self.not_code = false;
                self.read = Some(Read::new(code, 0));
            }
            None => self.not_code = true,
        }
    }
}

impl StepFlow for Krux {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: STEPS.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        match s {
            Step::Contents if self.contents_ok() => Some(Answer::Typed(self.text.bytes())),
            Step::Read | Step::Contents | Step::Make | Step::Code => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        self.file.live() || self.read.as_ref().is_some_and(Read::working)
    }

    fn begun(&self) -> bool {
        self.read.is_some() || !self.text.is_empty() || self.make_pass.holds_any()
    }

    fn cancel(&self) -> CancelOffer {
        if self.text.holds_any() || self.make_pass.holds_any() || self.read_pass.holds_any() {
            CancelOffer::Ask(Loss("krux.typed"))
        } else {
            CancelOffer::Now
        }
    }

    fn width(&self, s: Step) -> Width {
        match s {
            Step::Read | Step::Contents | Step::Make | Step::Code => Width::Column,
        }
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (Krux, FlowFx<Krux>) {
        (Krux::new(), FlowFx::<Krux>::none())
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Krux>, Refusal> {
        match self.at {
            Step::Read => {
                self.at = Step::Contents;
                Ok(FlowFx::<Krux>::none())
            }
            Step::Contents => {
                if self.text.is_empty() {
                    return Err(Refusal::Empty);
                }
                if self.text.bytes() > TEXT_MAX {
                    return Err(Refusal::TooLong);
                }
                if stick(&cx.view) {
                    return Err(Refusal::Stick);
                }
                self.at = Step::Make;
                Ok(FlowFx::<Krux>::none())
            }
            Step::Make => {
                if stick(&cx.view) {
                    return Err(Refusal::Stick);
                }
                if !self.make_pass.ready() {
                    return Err(Refusal::Passphrase);
                }
                if let Some(why) = self.options.problem() {
                    return Err(Refusal::Options(why));
                }
                // The seal is the session owner's: nothing is made here.
                Ok(FlowFx::<Krux>::none())
            }
            Step::Code => Ok(FlowFx::<Krux>::none()),
        }
    }

    fn back(&mut self) -> Back {
        match position(self.at) {
            0 => Back::Leave,
            n => {
                self.at = STEPS[n - 1];
                Back::Stepped
            }
        }
    }

    fn open(&mut self, s: Step) -> bool {
        if self.running() {
            return false;
        }
        let at = position(s);
        if !STEPS[..at].iter().all(|e| self.answered(*e)) || s == Step::Code {
            return false;
        }
        self.at = s;
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Krux> {
        match m {
            Own::Press(p) => self.press(p, cx),
            Own::Pass(slot, msg) => self.pass_msg(slot, msg, cx),
            Own::Taken { ticket, got } => {
                self.taken(ticket, got);
                FlowFx::<Krux>::none()
            }
        }
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Krux> {
        match n {
            // A stick arriving closes the read and empties every typed secret (`main`'s
            // `pass_field::stick_arrived` and the sheet's close).
            Notice::Facts(FactsChanged::Sticks) if stick(&cx.view) => {
                self.file.forget();
                self.read = None;
                for slot in [Slot::Read, Slot::Text, Slot::Make] {
                    let _ = faraday_pass_field::update(
                        self.pass_mut(slot),
                        faraday_pass_field::Msg::Clear,
                        cx,
                    );
                }
            }
            Notice::Left => self.reset(),
            Notice::Facts(_) | Notice::Hide | Notice::Shared(_) | Notice::LockStopped => {}
        }
        FlowFx::<Krux>::none()
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Press(Press::Open) if !view.facts.may_load_keys() => Some(Refusal::Stick),
            Own::Press(Press::Version(v)) if !WRITTEN_VERSIONS.contains(v) => {
                Some(Refusal::Options(Problem::Version))
            }
            Own::Press(Press::Id(n))
                if !matches!(
                    usize::from(*n),
                    faraday_keys::kef::DEFAULT_ID_LEN | faraday_keys::kef::LONG_ID_LEN
                ) =>
            {
                Some(Refusal::Options(Problem::Id))
            }
            Own::Press(_) | Own::Pass(..) | Own::Taken { .. } => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.reset();
        Ending::Cancelled
    }
}
