//! Step flows: a typed state machine driven by one runner (03 §9).

use crate::cx::{Ctx, View};
use crate::effects::{Effects, JobKind};
use crate::feature::{Feature, Notice};
use crate::lock::{AtLock, Carried, Holds, Loss, Losses};
use crate::message::{Message, Public};
use crate::shared::{Backups, HeldFiles};
use crate::words::{Allow, Drawn, Line, Refused, Withheld, Worded};

/// A flow of steps that the step-flow template runs and draws.
pub trait StepFlow: AtLock + Sized + 'static {
    /// The flow's steps: one enum, Copy, Public.
    type Step: Copy + Eq + Public;
    /// The flow's own messages (presses on a step's card, answers).
    type Own: Message;
    /// The messages the flow sends to its parent.
    type Out: Message + From<Ending>;
    /// The refusals the flow gives of its own.
    type Refusal: Refused;
    /// The value an answered step shows in Your choices. Public, so it can hold no secret.
    type Answer: Public;
    /// The job kinds this flow starts, whose busy line the flow's fill draws. Required, with no
    /// default: a flow that starts none says `&[]`.
    const JOBS: &'static [JobKind];
    /// Whether the flow holds wide content. `Column` is right for every flow that names no wide
    /// step; a flow cannot name one without declaring `Wide`.
    const REACH: Reach<Self::Step> = Reach::Column;
    /// The same for this one flow, where a type makes several kinds of flow and only one holds
    /// wide content (a wallet's backup, whose plan is the board).
    fn reach(&self) -> Reach<Self::Step> {
        Self::REACH
    }
    /// Who moves between the steps. `Navigation::Own` (the default): the flow writes `back` and
    /// `open` itself. `Navigation::Runner(go)`: the runner keeps which steps are done, Back goes to
    /// the step before, a row of Your choices opens only a step done or the first not done, and a
    /// page left and come back to stands at the first step not done; the flow gives `go`, the
    /// move itself, and writes neither `back` nor `open`. It overrides `row_refusal` for a row
    /// that cannot be reached though the runner would open it.
    const NAVIGATION: Navigation<Self> = Navigation::Own;

    // What the runner and present read.

    /// In order; whether the count is known.
    fn steps(&self) -> Steps<Self::Step>;
    /// The step the flow is at.
    fn at(&self) -> Self::Step;
    /// The answer the given step shows in Your choices, if it has one.
    fn answer(&self, s: Self::Step) -> Option<Self::Answer>;
    /// The first step Back may not reach.
    fn back_stop(&self) -> Option<Self::Step>;
    /// Whether a step is running.
    fn running(&self) -> bool;
    /// Listed among flows in progress.
    fn begun(&self) -> bool;
    /// What Cancel offers at this point.
    fn cancel(&self) -> CancelOffer;

    // What the runner calls.

    /// Starts the flow with what the page before it carried.
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (Self, FlowFx<Self>);
    /// Goes forward from the current step, or refuses.
    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Self>, Self::Refusal>;
    /// The open step's Continue, from the step's own state: the container draws it (F-owned
    /// here, never a feature's button). `Hidden` where the step goes on by its own presses.
    /// `Refused` must be what `forward` would refuse with: a flow computes both from one check.
    /// Required, with no default, so a flow that forgets to declare its steps does not compile
    /// (a silent `Hidden` left Krux and Silent payments with no way to their end).
    fn onward(&self, view: &View<'_>) -> Onward<Self::Refusal>;
    /// Goes back one step, or says the flow is left. Written by a flow on `Navigation::Own` only;
    /// on `Navigation::Runner` the runner's Back goes to the step before.
    fn back(&mut self) -> Back {
        Back::Leave
    }
    /// What going to step `to` (Back, or a row of Your choices) would clear that is kept nowhere
    /// else (a key being made, entries typed): the runner then asks before it goes (F351 point
    /// 8, as `cancel` asks at a Cancel) and calls `drop_work` on a yes. None goes without
    /// asking.
    fn loses(&self, _to: Self::Step) -> Option<Loss> {
        None
    }
    /// The work `loses` named, put away after the person's yes, before the move.
    fn drop_work(&mut self) {}
    /// A row of Your choices; false: not reachable. Written by a flow on `Navigation::Own` only;
    /// on `Navigation::Runner` the runner opens a step done or the first not done.
    fn open(&mut self, _s: Self::Step) -> bool {
        false
    }
    /// Why a row of Your choices cannot be opened now, before it is pressed: the row is drawn
    /// refused with these words, and a press on it shows them (04 section 5).
    fn row_refusal(&self, _s: Self::Step) -> Option<Self::Refusal> {
        None
    }
    /// The section of the guide that explains step `s` (`<place>.<part>`, a `**Key:**` line of
    /// `docs/guide`); none where the flow's guide page has no section for it, and the guide
    /// opens at the destination's page then.
    fn guide_part(&self, _s: Self::Step) -> Option<&'static str> {
        None
    }
    /// Takes one of the flow's own messages.
    fn own(&mut self, m: Self::Own, cx: &Ctx<'_>) -> FlowFx<Self>;
    /// Whether this message begins the flow afresh (Back up's and Seed checks' `Begin`): the
    /// runner starts the pane's scroll at the top there. Most flows are begun by `start`.
    fn begins(_m: &Self::Own) -> bool {
        false
    }
    /// Takes a notice from the runtime. The default does nothing with any (A47, as
    /// `Feature::notice`): the runner hides the flow at `Left` and `Hide` and keeps what it was
    /// given until a lock (A13).
    fn notice(&mut self, _n: &Notice<'_>, _cx: &Ctx<'_>) -> FlowFx<Self> {
        FlowFx::<Self>::none()
    }
    /// Which of the kernel's own refusals one of the flow's own messages takes (A26, A32), as
    /// `Feature::allow`; the flow is busy while `running`. The default takes every message.
    fn allow(_m: &Self::Own) -> Allow {
        Allow::ALWAYS
    }
    /// The person ended the flow (a Cancel, or Back from its first step): empty every typed
    /// secret and passphrase field the flow holds, and what it made. Required, with no default, so
    /// a flow cannot forget it; the runner calls it after `owes`, then `hide`. A page left is not
    /// an ending: the runner only hides then, and the flow keeps what it was given until a lock
    /// (A13); what a page left must drop that is no secret (an ask out, a job running) is the
    /// flow's `notice` of `Notice::Left`.
    fn discard(&mut self);
    /// The refusal the flow gives to a message, if it refuses it.
    fn refuses(&self, m: &Self::Own, view: &View<'_>) -> Option<Self::Refusal>;
    /// What the flow owes others once the person ended it, whether or not a page is behind it: the
    /// order to a session owner to forget what it holds on the flow's behalf (an aezeed, a set of
    /// shares), never a key, a vault or a file: `Owed` holds only changes of the `Forget` kind, so
    /// nothing else can be said. The runner asks it, then calls `discard`, at a cancel and at a
    /// Back that leaves; never at `Notice::Left`, which keeps the flow as it was until a lock (A13).
    fn owes(&mut self) -> Owed<Self> {
        Owed::none()
    }
    /// The flow is cancelled. No effects of its own: what it owes is `owes`.
    fn cancelled(&mut self) -> Ending;
    /// At a lock: what the next build's `start` needs. Most flows carry nothing.
    fn carry(&mut self, _into: &mut Carried) {}
    /// The files this flow holds for something under way, beside what its fields hold
    /// (`AtLock::held_files`, which `Flow` calls through this).
    fn held_in(&self, into: &mut HeldFiles) {
        AtLock::held_files(self, into);
    }
    /// What this flow says of the backups under way, beside what its fields say
    /// (`AtLock::backups`, which `Flow` calls through this).
    fn backups_in(&self, into: &mut Backups) {
        AtLock::backups(self, into);
    }
    /// What a lock that changes the mode would lose that a plain lock carries, beside what its
    /// fields name (`AtLock::lost_by_move`, which `Flow` calls through this).
    fn lost_by_move_in(&self) -> Losses {
        AtLock::lost_by_move(self)
    }
}

/// Who moves between a flow's steps (`StepFlow::NAVIGATION`).
pub enum Navigation<F: StepFlow> {
    /// The flow writes `back` and `open`.
    Own,
    /// The runner keeps which steps are done and moves by them; the flow's `go` puts the flow at
    /// the step, with whatever the move clears (what only a later step held).
    Runner(fn(&mut F, F::Step)),
}

/// Whether the open step has a Continue, and whether it is pressable.
pub enum Onward<R> {
    /// The step has none.
    Hidden,
    /// `forward` would accept.
    Ready,
    /// `forward` would refuse with this.
    Refused(R),
}

impl<R> Onward<R> {
    /// `Ready` where there is no refusal, else the refusal.
    pub fn of(refusal: Option<R>) -> Onward<R> {
        match refusal {
            None => Onward::Ready,
            Some(why) => Onward::Refused(why),
        }
    }
}

/// What the runner sends a flow.
pub enum FlowMsg<S, M> {
    /// Go forward.
    Forward,
    /// Go back.
    Back,
    /// Go forward again after a refusal.
    ForwardAgain,
    /// Open the given step from Your choices.
    Open(S),
    /// Ask to cancel.
    Cancel,
    /// Confirm the cancel.
    CancelSure,
    /// Decline the cancel.
    CancelNot,
    /// Confirm the move (a Back, a row of Your choices) that clears work.
    ClearSure,
    /// Decline the move that clears work.
    ClearNot,
    /// Open the sheet of Your choices (one-column windows, FLOW-CONTAINER §4).
    ChoicesOpen,
    /// Shut the sheet of Your choices.
    ChoicesClose,
    /// Scroll the open step's card one view down: what the small panel's foot sends in place of
    /// Continue while the end of a card that is read to its end is out of view.
    ReadOn(faraday_port::values::Anchor),
    /// One of the flow's own messages.
    Own(M),
}

/// The effects a flow gives, in its own messages and its parent's.
pub type FlowFx<F> =
    Effects<FlowMsg<<F as StepFlow>::Step, <F as StepFlow>::Own>, <F as StepFlow>::Out>;

mod sealed {
    pub trait Sealed {}
    impl Sealed for crate::shared::session::ForgetAezeed {}
    impl Sealed for crate::shared::session::ForgetSet {}
}

/// A session change that only makes the session forget something it holds for a flow (A29). Only
/// the kernel names them, so a flow cannot offer a change of a key, a vault or a file as owed.
pub trait Forget: sealed::Sealed + crate::shared::Change<Done = ()> + 'static {}
impl Forget for crate::shared::session::ForgetAezeed {}
impl Forget for crate::shared::session::ForgetSet {}

/// What a flow owes at its ending: orders to forget what a session owner holds on its behalf, and
/// nothing else. It cannot be made from effects, so a Cancel cannot remove a key,
/// a vault or a file (A29).
pub struct Owed<F: StepFlow>(FlowFx<F>);

impl<F: StepFlow> Owed<F> {
    /// Nothing owed.
    #[must_use]
    pub fn none() -> Self {
        Owed(Effects::none())
    }

    /// One more thing to forget; `then` is the message the answer becomes.
    #[must_use]
    pub fn forget<R: Forget>(self, what: R, then: fn(u8, ()) -> FlowMsg<F::Step, F::Own>) -> Self {
        Owed(self.0.change(what, 0u8, then))
    }

    /// The orders, for the runner to send.
    pub fn into_effects(self) -> FlowFx<F> {
        self.0
    }
}

impl<S: Public, M: Message> Message for FlowMsg<S, M> {
    fn kind(&self) -> &'static str {
        match self {
            FlowMsg::Forward => "flow.Forward",
            FlowMsg::Back => "flow.Back",
            FlowMsg::ForwardAgain => "flow.ForwardAgain",
            FlowMsg::Open(_) => "flow.Open",
            FlowMsg::Cancel => "flow.Cancel",
            FlowMsg::CancelSure => "flow.CancelSure",
            FlowMsg::CancelNot => "flow.CancelNot",
            FlowMsg::ClearSure => "flow.ClearSure",
            FlowMsg::ClearNot => "flow.ClearNot",
            FlowMsg::ChoicesOpen => "flow.ChoicesOpen",
            FlowMsg::ChoicesClose => "flow.ChoicesClose",
            FlowMsg::ReadOn(_) => "flow.ReadOn",
            FlowMsg::Own(m) => m.kind(),
        }
    }

    fn public(&self) -> Option<&dyn core::fmt::Debug> {
        match self {
            // not shown: a code name
            FlowMsg::Forward => Some(&"Forward"),
            // not shown: a code name
            FlowMsg::Back => Some(&"Back"),
            FlowMsg::ForwardAgain => Some(&"ForwardAgain"),
            FlowMsg::Open(s) => Some(s),
            // not shown: a code name
            FlowMsg::Cancel => Some(&"Cancel"),
            FlowMsg::CancelSure => Some(&"CancelSure"),
            FlowMsg::CancelNot => Some(&"CancelNot"),
            // not shown: a code name
            FlowMsg::ClearSure => Some(&"ClearSure"),
            // not shown: a code name
            FlowMsg::ClearNot => Some(&"ClearNot"),
            FlowMsg::ChoicesOpen => Some(&"ChoicesOpen"),
            FlowMsg::ChoicesClose => Some(&"ChoicesClose"),
            FlowMsg::ReadOn(_) => Some(&"ReadOn"),
            FlowMsg::Own(m) => m.public(),
        }
    }
}

/// A move that waits for the person's yes because it would clear work.
#[derive(Clone, Copy)]
enum Move<S> {
    Back,
    Open(S),
}

/// The state of a step flow: the kernel's part and the flow's own.
pub struct Flow<F: StepFlow> {
    inner: F,
    asking: Option<Loss>,
    /// A Back or a row asked first, for the work it would clear (`StepFlow::loses`): what is lost
    /// and the move waiting for the person's yes.
    clearing: Option<(Loss, Move<F::Step>)>,
    /// The sheet of Your choices is open: every message of the runner's but its opening shuts it
    /// (a row, Back, Cancel); the flow's own messages, which answer jobs, leave it open.
    choices_open: bool,
    refused: Option<F::Refusal>,
    again: Option<F::Step>,
    /// Steps the flow answered `open` with false at the current step: their rows are not live.
    shut: Vec<F::Step>,
    /// Counts the Backs that stepped back, the endings of the flow (a Back that leaves, a cancel)
    /// and the messages that begin it afresh: the pane's scroll is kept by it, so those start the
    /// pane at its top, and a forward step or a page left and resumed keeps its place.
    pane: u32,
    /// The steps done, for a flow on `Navigation::Runner`: each with whether it had an answer when
    /// it was done. A step is done when the flow went on from it; it stops being done once the
    /// flow clears the answer it had (a change before it that it no longer fits), and the record
    /// is gone with the flow's end and at a lock.
    done: Vec<(F::Step, bool)>,
}

impl<F: StepFlow> Flow<F> {
    /// Which pane the template scrolls: new at each Back that steps back, ending and fresh begin,
    /// so it starts at its top.
    pub fn pane(&self) -> u32 {
        self.pane
    }

    /// The guide's section of the step the flow stands at, if the flow has one for it.
    #[must_use]
    pub fn guide_part(&self) -> Option<&'static str> {
        self.inner.guide_part(self.inner.at())
    }

    /// Whether the flow is in progress: listed among the flows begun (`StepFlow::begun`), which a
    /// destination's count of flows in progress is made of.
    #[must_use]
    pub fn begun(&self) -> bool {
        self.inner.begun()
    }

    /// The flow the runner holds.
    pub fn inner(&self) -> &F {
        &self.inner
    }

    /// The loss that Cancel asks the person to accept, while it asks.
    pub fn asking(&self) -> Option<Loss> {
        self.asking
    }

    /// What the move that waits asks the person to let go (a Back or a row that would clear work),
    /// while it asks.
    pub fn clearing(&self) -> Option<Loss> {
        self.clearing.map(|(loss, _)| loss)
    }

    /// Whether the sheet of Your choices is open.
    pub fn choices_open(&self) -> bool {
        self.choices_open
    }

    /// The refusal shown, if any.
    pub fn refused(&self) -> Option<&F::Refusal> {
        self.refused.as_ref()
    }

    /// The step to go forward to again, if any.
    pub fn again(&self) -> Option<F::Step> {
        self.again
    }

    /// Whether the flow has answered that it cannot open this step from the current one.
    pub fn shut(&self, s: F::Step) -> bool {
        self.shut.contains(&s)
    }

    /// Whether the step is done (a flow on `Navigation::Runner`).
    #[must_use]
    pub fn is_done(&self, s: F::Step) -> bool {
        self.done.iter().any(|(d, _)| *d == s)
    }

    /// The first step not done, in the flow's order; none where every step is.
    fn first_open(&self) -> Option<F::Step> {
        self.inner
            .steps()
            .list
            .into_iter()
            .find(|s| !self.is_done(*s))
    }

    /// Whether a row may open the step: a step done or the first not done, never one further on.
    fn reachable(&self, step: F::Step) -> bool {
        let steps = self.inner.steps().list;
        let first = steps.iter().position(|s| !self.is_done(*s));
        match (steps.iter().position(|s| *s == step), first) {
            (Some(at), Some(first)) => at <= first,
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    /// The steps the flow went on from, since `from` (a place in `steps()`), are done; one whose
    /// answer is gone is not.
    fn keep_done(&mut self, from: usize) {
        if !matches!(F::NAVIGATION, Navigation::Runner(_)) {
            return;
        }
        let steps = self.inner.steps().list;
        let at = steps.iter().position(|s| *s == self.inner.at());
        if let Some(at) = at {
            for s in steps.iter().take(at).skip(from) {
                if !self.is_done(*s) {
                    let answered = self.inner.answer(*s).is_some();
                    self.done.push((*s, answered));
                }
            }
        }
        let inner = &self.inner;
        self.done
            .retain(|(s, answered)| !*answered || inner.answer(*s).is_some());
    }

    /// Where a step is in `steps()`.
    fn place_of(&self, step: F::Step) -> Option<usize> {
        self.inner.steps().list.iter().position(|s| *s == step)
    }

    /// Where the step the flow stands at is in `steps()`.
    fn place(&self) -> usize {
        self.place_of(self.inner.at()).unwrap_or(0)
    }

    /// A row of Your choices, or the step Back left: the flow's own `open` where it writes it, the
    /// runner's move (the refusal is `refuses`, which the gate asks first) where it does not.
    fn open_row(&mut self, step: F::Step, navigation: &Navigation<F>) {
        match navigation {
            Navigation::Runner(go) => go(&mut self.inner, step),
            Navigation::Own => {
                if !self.inner.open(step) {
                    self.shut.push(step);
                }
            }
        }
    }

    /// The step before the one the flow stands at; none at the first.
    fn before_here(&self) -> Option<F::Step> {
        let steps = self.inner.steps().list;
        let at = steps.iter().position(|s| *s == self.inner.at())?;
        at.checked_sub(1).and_then(|i| steps.get(i).copied())
    }

    /// A new pane: the template starts its scroll at the top (the one place the count is stepped).
    fn new_pane(&mut self) {
        self.pane = self.pane.wrapping_add(1);
    }

    /// The person ended the flow by a cancel or a Back that leaves, with or without a page behind
    /// it: what the flow owes is asked, then its secrets go (A13: the person's own discard).
    fn ended(&mut self) -> FlowFx<F> {
        let owed = self.inner.owes().into_effects();
        self.inner.discard();
        self.inner.hide();
        self.new_pane();
        self.done.clear();
        owed
    }
}

impl<F: StepFlow> AtLock for Flow<F> {
    fn holds(&self) -> Holds {
        self.inner.holds()
    }

    fn hide(&mut self) {
        self.inner.hide();
    }

    fn at_lock(&mut self) {
        self.inner.at_lock();
        self.done.clear();
    }

    fn stick_arrived(&mut self) {
        self.inner.stick_arrived();
    }

    fn held_files(&self, into: &mut HeldFiles) {
        self.inner.held_in(into);
    }

    fn backups(&self, into: &mut Backups) {
        self.inner.backups_in(into);
    }

    fn lost_by_move(&self) -> Losses {
        self.inner.lost_by_move_in()
    }
}

/// What the runner itself refuses (A29), or the flow's own refusal.
#[derive(Public)]
pub enum FlowRefusal<R: Refused> {
    /// Back, Open and Cancel while the step runs.
    Running,
    /// Back or Open to `back_stop()` or before.
    BackStop,
    /// Open of a step the flow answered it cannot open from the current one.
    NotOpen,
    /// Cancel where `cancel()` is `NotOffered`.
    NotOffered,
    /// The flow's own refusal.
    Own(R),
}

impl<R: Refused> Worded for FlowRefusal<R> {
    fn words(&self, show: &crate::cx::Show<'_>) -> Line {
        match self {
            FlowRefusal::Running => Line::Fixed(show.strings().flow_refused_running),
            FlowRefusal::BackStop => Line::Fixed(show.strings().flow_refused_back_stop),
            FlowRefusal::NotOffered => Line::Fixed(show.strings().flow_refused_not_offered),
            FlowRefusal::NotOpen => Line::Fixed(show.strings().flow_refused_not_open),
            FlowRefusal::Own(r) => r.words(show),
        }
    }
}

impl<R: Refused> Refused for FlowRefusal<R> {
    fn drawn(&self) -> Drawn {
        match self {
            FlowRefusal::Running
            | FlowRefusal::BackStop
            | FlowRefusal::NotOpen
            | FlowRefusal::NotOffered => Drawn::Dimmed,
            FlowRefusal::Own(r) => r.drawn(),
        }
    }
}

/// The kernel's own refusal of one of a flow's own messages (A26, A32), as `withheld` gives it for
/// the flow's feature: for the flow's `present`, which draws its own presses (`own_offer`).
pub fn withheld_own<F: StepFlow>(flow: &F, m: &F::Own, view: &View<'_>) -> Option<Withheld> {
    F::allow(m).withheld(view.mode.practice, || flow.running())
}

/// A step flow is a feature: the blanket impl whose `update` is the step-flow runner (A29).
impl<F: StepFlow> Feature for F {
    type State = Flow<F>;
    type Msg = FlowMsg<F::Step, F::Own>;
    type Out = F::Out;
    type Refusal = FlowRefusal<F::Refusal>;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (Self::State, Effects<Self::Msg, Self::Out>) {
        let (inner, effects) = <F as StepFlow>::start(carried, cx);
        let mut flow = Flow {
            inner,
            asking: None,
            clearing: None,
            choices_open: false,
            refused: None,
            again: None,
            shut: Vec::new(),
            pane: 0,
            done: Vec::new(),
        };
        // A flow that begins past its first step (the only key taken) has those steps done.
        flow.keep_done(0);
        (flow, effects)
    }

    fn update(
        state: &mut Self::State,
        msg: Self::Msg,
        cx: &Ctx<'_>,
    ) -> Effects<Self::Msg, Self::Out> {
        state.refused = None;
        // A move that waits for a yes is answered by `ClearSure` or `ClearNot`: any other press
        // of the runner's ends the ask (the flow's own answers leave it standing).
        let waiting = match &msg {
            FlowMsg::ClearSure => state.clearing.take(),
            FlowMsg::Own(_) => None,
            _ => {
                state.clearing = None;
                None
            }
        };
        if !matches!(msg, FlowMsg::ChoicesOpen | FlowMsg::Own(_)) {
            state.choices_open = false;
        }
        let before = state.inner.at();
        let from = state.place();
        let navigation = F::NAVIGATION;
        let mut from_first = false;
        let fx = match msg {
            FlowMsg::ChoicesOpen => {
                state.choices_open = true;
                Effects::none()
            }
            FlowMsg::ChoicesClose => Effects::none(),
            FlowMsg::ReadOn(card) => Effects::none().view(crate::ViewOrder::Down(card)),
            FlowMsg::Forward => {
                state.again = None;
                match state.inner.forward(cx) {
                    Ok(fx) => fx,
                    Err(refusal) => {
                        state.refused = Some(refusal);
                        Effects::none()
                    }
                }
            }
            FlowMsg::ClearSure => match waiting {
                Some((_, mv)) => {
                    state.inner.drop_work();
                    let msg = match mv {
                        Move::Back => FlowMsg::Back,
                        Move::Open(step) => FlowMsg::Open(step),
                    };
                    return <F as Feature>::update(state, msg, cx);
                }
                None => Effects::none(),
            },
            FlowMsg::ClearNot => Effects::none(),
            FlowMsg::Back => {
                let ask = state.before_here().and_then(|to| state.inner.loses(to));
                match ask {
                    Some(loss) => {
                        state.clearing = Some((loss, Move::Back));
                        Effects::none()
                    }
                    None => match navigation {
                        Navigation::Runner(go) => match state.before_here() {
                            Some(step) => {
                                go(&mut state.inner, step);
                                state.again = Some(before);
                                state.new_pane();
                                Effects::none()
                            }
                            None => state.ended().out(Ending::Left.into()),
                        },
                        Navigation::Own => match state.inner.back() {
                            Back::Stepped => {
                                state.again = Some(before);
                                state.new_pane();
                                Effects::none()
                            }
                            Back::Leave => state.ended().out(Ending::Left.into()),
                        },
                    },
                }
            }
            FlowMsg::ForwardAgain => match state.again.take() {
                Some(step) => {
                    state.open_row(step, &navigation);
                    Effects::none()
                }
                None => Effects::none(),
            },
            FlowMsg::Open(step) => match state.inner.loses(step) {
                Some(loss) => {
                    state.clearing = Some((loss, Move::Open(step)));
                    Effects::none()
                }
                None => {
                    state.again = None;
                    state.open_row(step, &navigation);
                    Effects::none()
                }
            },
            FlowMsg::Cancel => match state.inner.cancel() {
                CancelOffer::Now => {
                    let owed = state.ended();
                    owed.out(state.inner.cancelled().into())
                }
                CancelOffer::Ask(loss) => {
                    state.asking = Some(loss);
                    Effects::none()
                }
                CancelOffer::NotOffered => Effects::none(),
            },
            FlowMsg::CancelSure => match state.asking.take() {
                Some(_) => {
                    let owed = state.ended();
                    owed.out(state.inner.cancelled().into())
                }
                None => Effects::none(),
            },
            FlowMsg::CancelNot => {
                state.asking = None;
                Effects::none()
            }
            FlowMsg::Own(own) => {
                state.again = None;
                if F::begins(&own) {
                    state.new_pane();
                    state.done.clear();
                    from_first = true;
                }
                state.inner.own(own, cx)
            }
        };
        if state.inner.at() != before {
            state.inner.hide();
            state.shut.clear();
            // The flow's own press went back to an earlier step (Change the plan): that step
            // starts at its top, as one Back reaches.
            if !from_first && state.place() < from {
                state.new_pane();
            }
        }
        // The steps the flow went on from are done; one it cleared the answer of is not.
        state.keep_done(if from_first { 0 } else { from });
        fx
    }

    fn notice(
        state: &mut Self::State,
        notice: &Notice<'_>,
        cx: &Ctx<'_>,
    ) -> Effects<Self::Msg, Self::Out> {
        let before = state.inner.at();
        let from = state.place();
        let fx = state.inner.notice(notice, cx);
        state.keep_done(from);
        match notice {
            // A page left takes the flow's secrets off the screen and keeps everything it was
            // given, passphrase fields included, until a lock (A13): Resume finds it as it was.
            Notice::Left => {
                state.choices_open = false;
                state.clearing = None;
                // Come back to the first step not done, where the flow can open it.
                if let Navigation::Runner(go) = F::NAVIGATION
                    && !state.inner.running()
                    && let Some(first) = state.first_open()
                    && state.inner.row_refusal(first).is_none()
                    && state.place_of(first).is_some_and(|f| state.place() < f)
                {
                    go(&mut state.inner, first);
                }
                if state.inner.at() != before {
                    state.new_pane();
                }
                state.inner.hide();
            }
            Notice::Hide => state.inner.hide(),
            Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => {
                if state.inner.at() != before {
                    state.inner.hide();
                }
            }
        }
        fx
    }

    fn allow(msg: &Self::Msg) -> Allow {
        match msg {
            FlowMsg::Own(m) => F::allow(m),
            // The runner's own presses: it refuses Back, Open and Cancel while a step runs itself,
            // and Continue by the step's `onward`.
            FlowMsg::Forward
            | FlowMsg::Back
            | FlowMsg::ForwardAgain
            | FlowMsg::Open(_)
            | FlowMsg::Cancel
            | FlowMsg::CancelSure
            | FlowMsg::CancelNot
            | FlowMsg::ClearSure
            | FlowMsg::ClearNot
            | FlowMsg::ChoicesOpen
            | FlowMsg::ChoicesClose
            | FlowMsg::ReadOn(_) => Allow::ALWAYS,
        }
    }

    fn busy(state: &Self::State) -> bool {
        state.inner.running()
    }

    fn refuses(state: &Self::State, msg: &Self::Msg, view: &View<'_>) -> Option<Self::Refusal> {
        let inner = &state.inner;
        match msg {
            FlowMsg::CancelSure
            | FlowMsg::CancelNot
            | FlowMsg::ClearSure
            | FlowMsg::ClearNot
            | FlowMsg::ChoicesOpen
            | FlowMsg::ChoicesClose
            | FlowMsg::ReadOn(_) => None,
            FlowMsg::Forward => {
                // A step's own refusal is not answered here as a note: the press reaches
                // `forward`, whose refusal fills the foot (F339) and which `onward` declares.
                inner.running().then_some(FlowRefusal::Running)
            }
            FlowMsg::Back => {
                if inner.running() {
                    return Some(FlowRefusal::Running);
                }
                let steps = inner.steps().list;
                let here = steps.iter().position(|s| *s == inner.at())?;
                match here.checked_sub(1) {
                    Some(target) => reaches(inner, &steps, target).err(),
                    None => inner.back_stop().map(|_| FlowRefusal::BackStop),
                }
            }
            FlowMsg::ForwardAgain => {
                let step = state.again?;
                refuse_open(state, step)
            }
            FlowMsg::Open(step) => refuse_open(state, *step),
            FlowMsg::Cancel => {
                if inner.running() {
                    Some(FlowRefusal::Running)
                } else if inner.cancel() == CancelOffer::NotOffered {
                    Some(FlowRefusal::NotOffered)
                } else {
                    None
                }
            }
            FlowMsg::Own(own) => inner.refuses(own, view).map(FlowRefusal::Own),
        }
    }

    fn carry(state: &mut Self::State, into: &mut Carried) {
        state.inner.carry(into);
    }
}

/// Open and ForwardAgain: refused while the step runs and to the back stop or before.
fn refuse_open<F: StepFlow>(flow: &Flow<F>, step: F::Step) -> Option<FlowRefusal<F::Refusal>> {
    let inner = &flow.inner;
    if inner.running() {
        return Some(FlowRefusal::Running);
    }
    if flow.shut(step) {
        return Some(FlowRefusal::NotOpen);
    }
    if let Some(r) = inner.row_refusal(step) {
        return Some(FlowRefusal::Own(r));
    }
    if matches!(F::NAVIGATION, Navigation::Runner(_)) && !flow.reachable(step) {
        return Some(FlowRefusal::NotOpen);
    }
    let steps = inner.steps().list;
    let target = steps.iter().position(|s| *s == step)?;
    reaches(inner, &steps, target).err()
}

/// Whether Back or Open may reach the step at `target`: not at or before the back stop.
fn reaches<F: StepFlow>(
    inner: &F,
    steps: &[F::Step],
    target: usize,
) -> Result<(), FlowRefusal<F::Refusal>> {
    let stop = inner
        .back_stop()
        .and_then(|stop| steps.iter().position(|s| *s == stop));
    match stop {
        Some(stop) if target <= stop => Err(FlowRefusal::BackStop),
        Some(_) | None => Ok(()),
    }
}

/// The steps in order, and whether their count is known ("Step N of M" or "Step N").
pub struct Steps<S> {
    /// The steps, in order.
    pub list: Vec<S>,
    /// Whether the count is known.
    pub known: bool,
}

/// What Cancel offers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CancelOffer {
    /// Cancel ends the flow at once.
    Now,
    /// Cancel asks first, naming what is lost.
    Ask(Loss),
    /// Cancel is not offered.
    NotOffered,
}

/// What Back did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Back {
    /// Back moved to the step before.
    Stepped,
    /// Back left the flow.
    Leave,
}

/// How a flow ended: Back from its first step, a Cancel, or its last step done.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The person went Back from the first step.
    Left,
    /// The person cancelled.
    Cancelled,
    /// The last step was done.
    Finished,
}

/// Whether a flow holds wide content (LAYOUT §14).
///
/// `Column`: every step stands in the reading column (the pair where it fits). `Wide`: some step
/// holds wide content or runs full width; the card stands at the navigation's edge plus
/// `MARGIN_WIDE` on every step, and the function gives each step's width.
#[derive(Clone, Copy)]
pub enum Reach<S> {
    /// Every step stands in the reading column.
    Column,
    /// The card is wide on every step; the function gives each step's width.
    Wide(fn(S) -> Width),
}

/// How wide a step's card is (LAYOUT §14).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    /// The column width.
    Column,
    /// A wider card.
    Wide,
    /// The full width of the page.
    Full,
}
