//! The step-flow runner and its fill, over a test flow of three steps, which moves by itself
//! (`Two`) or by the runner (`Two<true>`).

use faraday_app_test::{TestView, seen, with_show};
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, CarryName, CarryValue, Ctx, Effects, Ending, Feature, Flow,
    FlowFx, FlowMsg, Holds, Line, Loss, Message, Navigation, Notice, Onward, Public, Refused, Show,
    StepFlow, Steps, View, Worded, route,
};
use faraday_organisms::Pressed;
use faraday_organisms::content::Content;
use faraday_port::bytes::Bytes;

use crate::flow::{ChoiceLine, FlowPress, ShowFlow};

mod confirm_checksum;
mod confirm_head;

#[derive(Public, Copy, PartialEq, Eq)]
enum Step {
    A,
    B,
    C,
}

const ALL: [Step; 3] = [Step::A, Step::B, Step::C];

#[derive(Message)]
enum Own {
    Go,
    Skip,
    /// The first step's answer goes, as a key removed takes a flow's.
    Forget,
    /// The step's job runs from now on.
    Work,
}

#[derive(Message)]
enum Out {
    Ended(Ending),
}

impl From<Ending> for Out {
    fn from(e: Ending) -> Out {
        Out::Ended(e)
    }
}

#[derive(Public, Copy, PartialEq, Eq)]
struct Nope;

impl Worded for Nope {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Fixed("Not now")
    }
}

impl Refused for Nope {}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Pressed)]
enum Press {
    Go,
}

impl From<Press> for Own {
    fn from(_: Press) -> Own {
        Own::Go
    }
}

/// What a test sets before the flow starts, carried in as the next build's start reads it.
#[derive(Public, Copy, PartialEq, Eq)]
struct Setup(u16);

const SETUP: CarryName = CarryName::new("test.setup", false, true);
const MARK: CarryName = CarryName::new("test.mark", false, true);
const RUNNING: u16 = 1;
const STOP_AT_B: u16 = 2;
const CANCEL_ASKS: u16 = 4;
const CANCEL_NOT_OFFERED: u16 = 8;
const FORWARD_BLOCKED: u16 = 16;
const GO_DENIED: u16 = 32;
const C_CLOSED: u16 = 64;
const STEPS_BACK_ON_LEFT: u16 = 128;
const LOSES: u16 = 256;
const KEYS_UNDER_B: u16 = 512;
const ONE_ROW_FOR_A_AND_B: u16 = 1024;
const NOTICE: u16 = 4096;
const HELD_ONWARD: u16 = 8192;

impl CarryValue for Setup {
    fn encode(&self) -> Bytes {
        Bytes::new(self.0.to_le_bytes().to_vec())
    }
    fn decode(bytes: &[u8]) -> Option<Setup> {
        let pair: [u8; 2] = bytes.get(..2)?.try_into().ok()?;
        Some(Setup(u16::from_le_bytes(pair)))
    }
}

#[derive(Public, Copy, PartialEq, Eq)]
struct Mark(u8);

impl CarryValue for Mark {
    fn encode(&self) -> Bytes {
        Bytes::new(vec![self.0])
    }
    fn decode(bytes: &[u8]) -> Option<Mark> {
        bytes.first().map(|b| Mark(*b))
    }
}

struct Two<const RUNNER: bool = false> {
    at: usize,
    setup: u16,
    hides: u32,
    discards: u32,
    owed: u32,
    notices: u32,
    went: u32,
    mark: u8,
    /// Whether the first step's answer is there.
    answered: bool,
    /// Work a move back would clear.
    work: bool,
}

impl<const RUNNER: bool> Two<RUNNER> {
    fn go(&mut self, s: Step) {
        self.at = ALL.iter().position(|x| *x == s).unwrap_or(self.at);
    }

    fn on(&self, bit: u16) -> bool {
        self.setup & bit != 0
    }
}

impl<const RUNNER: bool> AtLock for Two<RUNNER> {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds::NONE
    }
    fn hide(&mut self) {
        self.hides += 1;
    }
    fn at_lock(&mut self) {
        self.mark = 0;
    }
}

impl<const RUNNER: bool> StepFlow for Two<RUNNER> {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Nope;
    type Answer = u8;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];
    const NAVIGATION: Navigation<Self> = if RUNNER {
        Navigation::Runner(Self::go)
    } else {
        Navigation::Own
    };

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: ALL.to_vec(),
            known: true,
        }
    }
    fn at(&self) -> Step {
        ALL[self.at]
    }
    fn answer(&self, s: Step) -> Option<u8> {
        match s {
            Step::A => self.answered.then_some(1),
            Step::B => Some(1),
            Step::C => None,
        }
    }
    fn back_stop(&self) -> Option<Step> {
        self.on(STOP_AT_B).then_some(Step::B)
    }
    fn running(&self) -> bool {
        self.on(RUNNING)
    }
    fn begun(&self) -> bool {
        self.at > 0
    }
    fn cancel(&self) -> CancelOffer {
        if self.on(CANCEL_NOT_OFFERED) {
            CancelOffer::NotOffered
        } else if self.on(CANCEL_ASKS) {
            CancelOffer::Ask(Loss::new("test.work", |s| s.flow_loss_keygen_entries))
        } else {
            CancelOffer::Now
        }
    }

    fn start(carried: &mut Carried, _cx: &Ctx<'_>) -> (Self, FlowFx<Self>) {
        let setup = carried.take::<Setup>(SETUP).map_or(0, |s| s.0);
        let two = Two {
            at: 0,
            setup,
            hides: 0,
            discards: 0,
            owed: 0,
            notices: 0,
            went: 0,
            mark: 7,
            answered: true,
            work: true,
        };
        (two, Effects::none())
    }
    fn onward(&self, _view: &View<'_>) -> Onward<Nope> {
        if self.on(HELD_ONWARD) {
            Onward::Ready
        } else {
            Onward::Hidden
        }
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<Self>, Nope> {
        if self.on(FORWARD_BLOCKED) {
            return Err(Nope);
        }
        if self.at + 1 == ALL.len() {
            return Ok(Effects::none().out(Ending::Finished.into()));
        }
        self.at += 1;
        Ok(Effects::none())
    }
    fn back(&mut self) -> Back {
        if self.at == 0 {
            return Back::Leave;
        }
        self.at -= 1;
        Back::Stepped
    }
    fn open(&mut self, s: Step) -> bool {
        if s == Step::C && self.on(C_CLOSED) {
            return false;
        }
        match ALL.iter().position(|x| *x == s) {
            Some(n) => {
                self.at = n;
                true
            }
            None => false,
        }
    }
    fn loses(&self, _to: Step) -> Option<Loss> {
        (self.on(LOSES) && self.work)
            .then(|| Loss::new("test.work", |s| s.flow_loss_keygen_entries))
    }
    fn drop_work(&mut self) {
        self.work = false;
    }
    fn begins(m: &Own) -> bool {
        matches!(m, Own::Go)
    }
    fn own(&mut self, m: Own, _cx: &Ctx<'_>) -> FlowFx<Self> {
        match m {
            Own::Go => self.went += 1,
            Own::Skip => self.at = 2,
            Own::Forget => self.answered = false,
            Own::Work => self.setup |= RUNNING,
        }
        Effects::none()
    }
    fn notice(&mut self, n: &Notice<'_>, _cx: &Ctx<'_>) -> FlowFx<Self> {
        self.notices += 1;
        if matches!(n, Notice::Left) && self.on(STEPS_BACK_ON_LEFT) {
            self.at = 0;
        }
        Effects::none()
    }
    fn discard(&mut self) {
        self.discards += 1;
    }
    fn owes(&mut self) -> faraday_kernel::Owed<Self> {
        self.owed += 1;
        faraday_kernel::Owed::none().forget(faraday_kernel::session::ForgetSet, |_, ()| {
            FlowMsg::Own(Own::Go)
        })
    }
    fn refuses(&self, m: &Own, _view: &View<'_>) -> Option<Nope> {
        (self.on(GO_DENIED) && matches!(m, Own::Go)).then_some(Nope)
    }
    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
    fn carry(&mut self, into: &mut Carried) {
        into.put(MARK, &Mark(self.mark));
    }
}

impl<const RUNNER: bool> ShowFlow for Two<RUNNER> {
    fn onward_held(&self, _at: Step, _view: &View<'_>, _show: &Show<'_>) -> bool {
        self.on(HELD_ONWARD)
    }

    type Press = Press;

    fn title(&self, _s: Step, _show: &Show<'_>) -> Line {
        Line::Fixed("A step")
    }
    fn cancel_question(&self, _show: &Show<'_>) -> &'static str {
        "Cancel the two steps?"
    }
    fn choice(&self, _a: &u8, _show: &Show<'_>) -> ChoiceLine {
        ChoiceLine::plain(Line::Fixed("Chosen"))
    }
    fn row_of(&self, s: Step) -> Step {
        if self.on(ONE_ROW_FOR_A_AND_B) && s == Step::B {
            Step::A
        } else {
            s
        }
    }
    fn rows_under(
        &self,
        s: Step,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Vec<crate::flow::KeyLine<Self::Press>> {
        if self.on(KEYS_UNDER_B) && s == Step::B {
            vec![crate::flow::KeyLine {
                fingerprint: Line::Fixed("0a1b2c3d"),
                name: Line::Fixed("Spending"),
                mark: Some(Line::Fixed("Signs here")),
                press: None,
            }]
        } else {
            Vec::new()
        }
    }
    fn notice_line(
        &self,
        _view: &View<'_>,
        _show: &Show<'_>,
    ) -> Option<crate::flow::NoticeLine<Press>> {
        self.on(NOTICE).then(|| crate::flow::NoticeLine {
            head: "A notice",
            body: faraday_text::Text::of("What it says"),
            action: "OK",
            press: Press::Go,
        })
    }
    fn card<'s>(
        &'s self,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> Content<'s, FlowPress<Step, Press>> {
        Content(Vec::new())
    }
}

type Msg = FlowMsg<Step, Own>;

fn started(setup: u16) -> Flow<Two> {
    begun(setup)
}

/// The flow whose steps the runner moves.
fn steered(setup: u16) -> Flow<Two<true>> {
    begun(setup)
}

fn begun<const RUNNER: bool>(setup: u16) -> Flow<Two<RUNNER>> {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut carried = Carried::empty();
    carried.put(SETUP, &Setup(setup));
    <Two<RUNNER> as Feature>::start(&mut carried, &cx).0
}

/// One message through `route`: the flow's effects seen, and how many refusals and outs.
fn sent<const RUNNER: bool>(flow: &mut Flow<Two<RUNNER>>, msg: Msg) -> (usize, Vec<Ending>) {
    let tv = TestView::device();
    let cx = tv.ctx();
    let s = seen(route::<Two<RUNNER>>(flow, msg, &cx));
    let ends = s.outs.into_iter().map(|Out::Ended(e)| e).collect();
    (s.refused.len(), ends)
}

/// One message through `route`: how many of what the flow owes were sent on, and the endings.
fn paid(flow: &mut Flow<Two>, msg: Msg) -> (usize, usize) {
    let tv = TestView::device();
    let cx = tv.ctx();
    let s = seen(route::<Two>(flow, msg, &cx));
    (s.changes.len(), s.outs.len())
}

fn at<const RUNNER: bool>(flow: &Flow<Two<RUNNER>>) -> Step {
    flow.inner().at()
}

/// Invariant: A step flow that moves to another step takes any secret its old step showed off the screen at once, whether the person pressed Forward or an answer moved it on.
/// Regression: The runner stopped calling `hide` when the step changed (main 9b1480bf6, f4aed390e).
/// Owner: app
#[test]
fn a_step_that_changes_hides_what_the_old_one_showed() {
    let mut flow = started(0);
    assert!(sent(&mut flow, FlowMsg::Forward).1.is_empty());
    assert_eq!(at(&flow), Step::B);
    assert_eq!(flow.inner().hides, 1);
    sent(&mut flow, FlowMsg::Own(Own::Skip));
    assert_eq!(at(&flow), Step::C);
    assert_eq!(flow.inner().hides, 2);
    sent(&mut flow, FlowMsg::Own(Own::Go));
    assert_eq!(flow.inner().went, 1);
    assert_eq!(flow.inner().hides, 2);
}

/// Invariant: Back and Open while the step is working are refused with one refusal (`Fx::Refused`) and change nothing, and Back to a step before the back stop is refused the same way.
/// Regression: The runner's refusal of Back and Open was dropped, so a press went to the flow.
/// Owner: app
#[test]
fn a_refused_press_gives_one_refusal_and_changes_nothing() {
    let mut running = started(RUNNING);
    sent(&mut running, FlowMsg::Own(Own::Skip));
    assert_eq!(at(&running), Step::C);
    for msg in [
        FlowMsg::Forward,
        FlowMsg::Back,
        FlowMsg::Open(Step::A),
        FlowMsg::Cancel,
    ] {
        let (refused, ends) = sent(&mut running, msg);
        assert_eq!((refused, ends.len()), (1, 0));
        assert_eq!(at(&running), Step::C);
    }
    let mut stopped = started(STOP_AT_B);
    sent(&mut stopped, FlowMsg::Forward);
    sent(&mut stopped, FlowMsg::Forward);
    assert_eq!(at(&stopped), Step::C);
    assert_eq!(sent(&mut stopped, FlowMsg::Back).0, 1);
    assert_eq!(sent(&mut stopped, FlowMsg::Open(Step::B)).0, 1);
    assert_eq!(sent(&mut stopped, FlowMsg::Open(Step::A)).0, 1);
    assert_eq!(at(&stopped), Step::C);
}

/// Invariant: A flow's own refusal of one of its messages gives one `Fx::Refused` with the refusal's words and no other effect, a note least of all, and the flow does not see the message.
/// Regression: The runner answered `refuses` with nothing, so the flow's own gate was skipped; or `route` gave the refusal as a note, which the frames show nowhere, so the person never read why the press did nothing.
/// Owner: app
#[test]
fn the_flows_own_refusal_stops_its_message() {
    let mut flow = started(GO_DENIED);
    let tv = TestView::device();
    let cx = tv.ctx();
    let s = seen(route::<Two>(&mut flow, FlowMsg::Own(Own::Go), &cx));
    assert_eq!(s.order, [faraday_app_test::Kind::Refused]);
    let words = tv.showing(|_, show| match s.refused[0].words(show) {
        Line::Fixed(text) => text.to_string(),
        Line::Filled(text) => text.as_str().to_string(),
    });
    assert_eq!(words, "Not now");
    assert_eq!(flow.inner().went, 0);
    assert_eq!(sent(&mut flow, FlowMsg::Own(Own::Skip)).0, 0);
}

/// Invariant: A Forward the step refuses stays where it is and its refusal stays at the foot until the next press.
/// Regression: The runner dropped the refusal from `forward`, or kept it past the next message.
/// Owner: app
#[test]
fn a_refused_forward_shows_at_the_foot_until_the_next_press() {
    let mut flow = started(FORWARD_BLOCKED);
    assert_eq!(sent(&mut flow, FlowMsg::Forward).0, 0);
    assert_eq!(at(&flow), Step::A);
    assert!(flow.refused().is_some());
    sent(&mut flow, FlowMsg::Own(Own::Go));
    assert!(flow.refused().is_none());
}

/// Invariant: Back from the first step leaves the flow, and a step Back left is the one the mouse's forward button opens again.
/// Regression: The runner ended the flow at Back from any step, or forgot the step Back left.
/// Owner: app
#[test]
fn back_leaves_from_the_first_step_and_forward_again_reopens() {
    let mut flow = started(0);
    assert_eq!(sent(&mut flow, FlowMsg::Back).1, vec![Ending::Left]);
    sent(&mut flow, FlowMsg::Forward);
    sent(&mut flow, FlowMsg::Forward);
    assert_eq!(at(&flow), Step::C);
    sent(&mut flow, FlowMsg::Back);
    assert_eq!(at(&flow), Step::B);
    assert_eq!(flow.again(), Some(Step::C));
    sent(&mut flow, FlowMsg::ForwardAgain);
    assert_eq!(at(&flow), Step::C);
    assert_eq!(flow.again(), None);
}

/// Invariant: Cancel ends the flow at once where it asks nothing, waits for the person's answer where it asks, and is refused where the flow offers none.
/// Regression: The runner ended the flow at Cancel without asking, or at Keep going.
/// Owner: app
#[test]
fn cancel_asks_where_the_flow_asks() {
    let mut now = started(0);
    assert_eq!(sent(&mut now, FlowMsg::Cancel).1, vec![Ending::Cancelled]);

    let mut asks = started(CANCEL_ASKS);
    assert!(sent(&mut asks, FlowMsg::Cancel).1.is_empty());
    assert!(asks.asking().is_some());
    assert!(sent(&mut asks, FlowMsg::CancelNot).1.is_empty());
    assert!(asks.asking().is_none());
    sent(&mut asks, FlowMsg::Cancel);
    assert_eq!(
        sent(&mut asks, FlowMsg::CancelSure).1,
        vec![Ending::Cancelled]
    );
    assert!(asks.asking().is_none());

    let mut none = started(CANCEL_NOT_OFFERED);
    assert_eq!(sent(&mut none, FlowMsg::Cancel).0, 1);
}

/// Invariant: Every notice reaches the flow, and a notice that the flow's pages were left or that secrets must go takes its secrets off the screen; no notice empties the flow, a page left included, so what was typed is kept until a lock.
/// Regression: The blanket impl answered notices with nothing, or hid only at a step change, or the runner emptied a flow whose page was left, so a flow resumed came back without its typed entries and passphrase.
/// Owner: app
#[test]
fn notices_reach_the_flow_and_left_hides() {
    let mut flow = started(0);
    let tv = TestView::device();
    let cx = tv.ctx();
    let _ = <Two as Feature>::notice(&mut flow, &Notice::LockStopped, &cx);
    assert_eq!((flow.inner().notices, flow.inner().hides), (1, 0));
    let _ = <Two as Feature>::notice(&mut flow, &Notice::Left, &cx);
    let _ = <Two as Feature>::notice(&mut flow, &Notice::Hide, &cx);
    assert_eq!((flow.inner().notices, flow.inner().hides), (3, 2));
    assert_eq!(flow.inner().discards, 0);
}

/// Invariant: A flow the person ends by a cancel, a confirmed cancel or a Back that leaves asks what the flow owes, sends it on and empties its secrets, once each; a step's Back and a page left do neither, so the flow is resumed as it was.
/// Regression: The runner dropped what the flow owed, so a cancelled flow's aezeed or set stayed held in the session until a lock, or a page left made the session forget the set a flow resumed still needed.
/// Owner: app
#[test]
fn every_ending_of_a_flow_pays_what_it_owes_and_empties_it() {
    let mut cancel = started(0);
    assert_eq!(paid(&mut cancel, FlowMsg::Cancel), (1, 1));
    assert_eq!(cancel.inner().discards, 1);

    let mut sure = started(CANCEL_ASKS);
    assert_eq!(paid(&mut sure, FlowMsg::Cancel), (0, 0));
    assert_eq!(sure.inner().discards, 0);
    assert_eq!(paid(&mut sure, FlowMsg::CancelSure), (1, 1));
    assert_eq!(sure.inner().discards, 1);

    let mut back = started(0);
    paid(&mut back, FlowMsg::Forward);
    assert_eq!(paid(&mut back, FlowMsg::Back), (0, 0));
    assert_eq!(back.inner().discards, 0);
    assert_eq!(paid(&mut back, FlowMsg::Back), (1, 1));
    assert_eq!(back.inner().discards, 1);

    // The page left: nothing is owed and nothing emptied.
    let mut gone = started(0);
    let tv = TestView::device();
    let sent_on = seen(<Two as Feature>::notice(
        &mut gone,
        &Notice::Left,
        &tv.ctx(),
    ));
    assert_eq!((sent_on.changes.len(), gone.inner().discards), (0, 0));
}

/// Invariant: At a lock a flow carries only what its own `carry` puts in, and the wipe leaves nothing of it in the state.
/// Regression: The blanket impl's `carry` put nothing in, or `at_lock` did not reach the flow's state.
/// Owner: app
#[test]
fn a_lock_carries_what_the_flow_says_and_wipes_the_rest() {
    let mut flow = started(0);
    let mut into = Carried::empty();
    <Two as Feature>::carry(&mut flow, &mut into);
    assert_eq!(into.take::<Mark>(MARK), Some(Mark(7)));
    flow.at_lock();
    assert_eq!(flow.inner().mark, 0);
}

/// Invariant: A flow whose steps the runner moves goes Back one step at a time, and a row of Your choices opens a step done or the first not done, never one further on; ended, it begins with none done.
/// Regression: The runner opened any row pressed, so a step was reached with nothing chosen before it, or kept the steps done of a flow ended.
/// Owner: app
#[test]
fn a_row_opens_no_step_past_the_first_not_done() {
    let mut flow = steered(0);
    assert_eq!(sent(&mut flow, FlowMsg::Open(Step::B)).0, 1);
    assert_eq!(at(&flow), Step::A);
    sent(&mut flow, FlowMsg::Forward);
    sent(&mut flow, FlowMsg::Forward);
    sent(&mut flow, FlowMsg::Back);
    assert_eq!(at(&flow), Step::B);
    assert_eq!(flow.again(), Some(Step::C));
    assert_eq!(sent(&mut flow, FlowMsg::Open(Step::A)).0, 0);
    assert_eq!(at(&flow), Step::A);
    assert_eq!(sent(&mut flow, FlowMsg::Open(Step::C)).0, 0);
    assert_eq!(at(&flow), Step::C, "the first step not done");
    sent(&mut flow, FlowMsg::Open(Step::A));
    assert_eq!(sent(&mut flow, FlowMsg::Back).1, vec![Ending::Left]);
    assert_eq!(sent(&mut flow, FlowMsg::Open(Step::B)).0, 1);
}

/// Invariant: A step whose answer is gone is not done any more, and no row past it opens.
/// Regression: The runner kept a step done once done, so after a flow's key was removed its later steps opened with no key.
/// Owner: app
#[test]
fn a_step_whose_answer_is_gone_is_done_no_more() {
    let mut flow = steered(0);
    sent(&mut flow, FlowMsg::Own(Own::Skip));
    assert!(flow.is_done(Step::A) && flow.is_done(Step::B));
    sent(&mut flow, FlowMsg::Own(Own::Forget));
    assert!(!flow.is_done(Step::A) && flow.is_done(Step::B));
    assert_eq!(sent(&mut flow, FlowMsg::Open(Step::B)).0, 1);
}

/// Invariant: A flow gone Back in and left is come back to at its first step not done; one whose step is working is not moved.
/// Regression: The flow resumed stood at the step Back had reached, as if the later ones were still to do, or was moved under the job it waits for.
/// Owner: app
#[test]
fn a_flow_come_back_to_stands_at_its_first_step_not_done() {
    let tv = TestView::device();
    for (works, stands) in [(false, Step::C), (true, Step::A)] {
        let mut flow = steered(0);
        sent(&mut flow, FlowMsg::Own(Own::Skip));
        sent(&mut flow, FlowMsg::Back);
        sent(&mut flow, FlowMsg::Back);
        if works {
            sent(&mut flow, FlowMsg::Own(Own::Work));
        }
        assert_eq!(at(&flow), Step::A);
        let _ = <Two<true> as Feature>::notice(&mut flow, &Notice::Left, &tv.ctx());
        assert_eq!(at(&flow), stands);
    }
}

/// Invariant: A lock empties a flow's record of the steps done.
/// Regression: The steps done outlived the lock, so the flow, back at its first step, offered later steps no choice stood for.
/// Owner: app
#[test]
fn a_lock_forgets_the_steps_done() {
    let mut flow = steered(0);
    sent(&mut flow, FlowMsg::Own(Own::Skip));
    assert!(flow.is_done(Step::A));
    flow.at_lock();
    assert!(!flow.is_done(Step::A) && !flow.is_done(Step::B));
}

/// Invariant: A Back or a row that would clear work moves nothing until the person says yes; a no, any other press of the runner's and a page left end the ask, and a yes with no ask out does nothing.
/// Regression: The move went at once and the entries typed were gone, or an ask left standing let a later yes clear work the person had kept.
/// Owner: app
#[test]
fn a_move_that_clears_work_waits_for_a_yes() {
    let tv = TestView::device();
    let mut flow = started(LOSES);
    sent(&mut flow, FlowMsg::Forward);
    for by_row in [false, true] {
        for end in [Some(Msg::ClearNot), Some(Msg::ChoicesOpen), None] {
            let ask = if by_row {
                Msg::Open(Step::A)
            } else {
                Msg::Back
            };
            sent(&mut flow, ask);
            assert!(flow.clearing().is_some());
            sent(&mut flow, FlowMsg::Own(Own::Go));
            assert!(flow.clearing().is_some(), "the flow's own answers leave it");
            match end {
                Some(press) => {
                    sent(&mut flow, press);
                }
                None => {
                    let _ = <Two as Feature>::notice(&mut flow, &Notice::Left, &tv.ctx());
                }
            }
            assert!(flow.clearing().is_none());
            sent(&mut flow, FlowMsg::ClearSure);
            assert_eq!(at(&flow), Step::B);
            assert!(flow.inner().work, "nothing is cleared without a yes");
        }
    }
    sent(&mut flow, FlowMsg::Back);
    sent(&mut flow, FlowMsg::ClearSure);
    assert_eq!(at(&flow), Step::A);
    assert!(!flow.inner().work);
}

/// Invariant: A row of Your choices the flow could not open is refused from then on, its reason given at each press, until the step changes.
/// Regression: The runner ignored the flow's answer that it could not open a step, so the row stayed live.
/// Owner: app
#[test]
fn a_row_the_flow_cannot_open_is_refused() {
    let mut flow = started(C_CLOSED);
    assert_eq!(sent(&mut flow, FlowMsg::Open(Step::C)).0, 0);
    assert_eq!(at(&flow), Step::A);
    assert!(flow.shut(Step::C));
    assert_eq!(sent(&mut flow, FlowMsg::Open(Step::C)).0, 1);
    sent(&mut flow, FlowMsg::Forward);
    assert!(!flow.shut(Step::C));
}

/// Invariant: A flow's Cancel sheet is titled with the flow's own question, with one line naming what is lost under it, and Keep going is its way out.
/// Regression: The sheet's title was the loss's words with a generic "Cancel and lose", the same on every flow; or the loss's name was pasted into the line.
/// Owner: app
#[test]
fn the_cancel_sheet_asks_the_flows_question() {
    use faraday_organisms::content::Block;
    let mut asks = started(CANCEL_ASKS);
    sent(&mut asks, FlowMsg::Cancel);
    let tv = TestView::device();
    let (title, line, close) = tv.showing(|view, show| {
        let model = crate::fill(&asks, view, show);
        let sheet = &model.asking_sheet().expect("the sheet is up").sheet;
        let words = |b: &Block<'_, _>| match b {
            Block::Headline(s) => s.as_str().to_string(),
            Block::Para(p) => p.runs.iter().map(|(s, _)| s.as_str()).collect(),
            _ => String::new(),
        };
        (
            words(&sheet.body.0[0]),
            words(&sheet.body.0[1]),
            sheet.close.clone(),
        )
    });
    assert_eq!(title, "Cancel the two steps?");
    assert!(
        line.contains(faraday_strings::EN.flow_loss_keygen_entries),
        "{line}"
    );
    assert!(!line.contains("test.work"), "the loss's name: {line}");
    assert!(close == faraday_organisms::Close::Press(FlowPress::CancelNot));
}

/// Invariant: A notice the flow declares is placed by the template as the flow's dialog, its head, its text and its one action, the action and the dialog's close each sending the flow's own press; while Cancel asks, Cancel's question stands instead.
/// Regression: The fill drops the declared notice, so a notice a flow must show (Make a new wallet's child seed notice, F166) never reaches the screen, or its close does nothing, or it hides Cancel's question.
/// Owner: app
#[test]
fn a_declared_notice_is_the_flows_dialog() {
    use faraday_organisms::content::Block;
    use faraday_organisms::{Close, Offered};
    let tv = TestView::device();
    let sheet = |flow: &Flow<Two>| {
        tv.showing(|view, show| {
            let model = crate::fill(flow, view, show);
            model.asking_sheet().map(|d| {
                let words: Vec<String> = d
                    .sheet
                    .body
                    .0
                    .iter()
                    .map(|b| match b {
                        Block::Headline(s) => s.as_str().to_string(),
                        Block::Para(p) => p.runs.iter().map(|(s, _)| s.as_str()).collect(),
                        _ => String::new(),
                    })
                    .collect();
                let actions: Vec<(String, bool)> = d
                    .sheet
                    .foot
                    .items
                    .iter()
                    .map(|b| {
                        (
                            b.label.as_str().to_string(),
                            b.offered == Offered::Yes(FlowPress::Own(Press::Go)),
                        )
                    })
                    .collect();
                (
                    words,
                    actions,
                    d.sheet.close == Close::Press(FlowPress::Own(Press::Go)),
                )
            })
        })
    };
    let quiet = started(0);
    assert!(sheet(&quiet).is_none(), "no notice declared, no dialog");
    let mut flow = started(NOTICE | CANCEL_ASKS);
    assert_eq!(
        sheet(&flow),
        Some((
            vec!["A notice".to_string(), "What it says".to_string()],
            vec![("OK".to_string(), true)],
            true
        ))
    );
    sent(&mut flow, FlowMsg::Cancel);
    let asking = sheet(&flow).expect("Cancel's question");
    assert_eq!(
        asking.0.first().map(String::as_str),
        Some("Cancel the two steps?")
    );
}

/// Invariant: A job of a feature's kind that runs shows its busy line with the share done where it counts, and a job of another kind, or none, shows nothing.
/// Regression: The busy line was left unwritten, so a running job drew no line or the page panicked.
/// Owner: app
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "V27: a test of the kernel's own busy line"
)]
fn a_running_job_shows_its_busy_line() {
    use faraday_kernel::{JobKind, Running};
    const MAKE: JobKind = JobKind("vault-make");
    let run = |kind, done, of| Running {
        kind,
        began_ms: 0,
        done,
        of,
    };
    with_show(|show| {
        let none: [Running; 0] = [];
        assert!(crate::busy(&none, MAKE, show).is_none());
        let other = [run(JobKind("vault-unlock.stretch"), 1, 2)];
        assert!(crate::busy(&other, MAKE, show).is_none());
        let counted = [run(MAKE, 1, 4)];
        let model = crate::busy(&counted, MAKE, show);
        let model = model.expect("a running job shows its line");
        assert!(!model.line().as_str().is_empty());
        assert_eq!(model.done(), Some(0.25));
        let uncounted = [run(MAKE, 0, 0)];
        let model = crate::busy(&uncounted, MAKE, show).expect("an uncounted job shows its line");
        assert_eq!(model.done(), None);
    });
}

/// Invariant: A flow's fill draws no busy line for a job the flow does not start, while it is not working itself.
/// Regression: The fill draws the busy line of any running job, so a flow that starts none shows another feature's work.
/// Owner: app
#[test]
fn a_flow_that_starts_no_job_draws_no_busy_line_for_anothers() {
    let flow = started(0);
    let tv = TestView::device().with_running(faraday_kernel::JobKind("session.kef_open"));
    let drawn = tv.showing(|view, show| crate::fill(&flow, view, show).busy_line().is_some());
    assert!(!drawn);
}

/// Invariant: A step flow's pane is the same after a forward step and after its page is left and resumed (`Notice::Left`), and a new one after a Back that steps back, a Back that leaves and a message that begins the flow afresh, so its scroll is kept across forward steps and a resume and starts at the top at the others.
/// Regression: The pane's scroll kept after Back or a fresh begin, lost at a forward step, or reset when the person leaves the page and comes back to a flow still open.
/// Owner: app
#[test]
fn the_pane_is_new_at_a_back_an_ending_and_a_begin_alone() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let (mut flow, _) = <Two as Feature>::start(&mut Carried::empty(), &cx);
    let opened = flow.pane();
    let _ = route::<Two>(&mut flow, FlowMsg::Forward, &cx);
    assert_eq!(flow.pane(), opened);
    let _ = <Two as Feature>::notice(&mut flow, &Notice::Left, &cx);
    assert_eq!(
        flow.pane(),
        opened,
        "a page left and resumed keeps its pane"
    );
    let _ = route::<Two>(&mut flow, FlowMsg::Back, &cx);
    let stepped = flow.pane();
    assert_ne!(stepped, opened);
    let _ = route::<Two>(&mut flow, FlowMsg::Own(Own::Go), &cx);
    let begun = flow.pane();
    assert_ne!(begun, stepped, "a fresh begin has a new pane");
    let _ = route::<Two>(&mut flow, FlowMsg::Back, &cx);
    assert_ne!(flow.pane(), begun, "a Back that leaves has a new pane");
}

/// Invariant: A flow whose own notice of its page left moves it to another step opens on a new pane, so its next opening shows Your choices from the top.
/// Regression: A flow put back to its first step when its page was left kept the pane's old scroll, so it opened again with Your choices scrolled past its few rows.
/// Owner: app
#[test]
fn a_flow_that_steps_back_when_left_has_a_new_pane() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut flow = started(STEPS_BACK_ON_LEFT);
    let _ = route::<Two>(&mut flow, FlowMsg::Forward, &cx);
    let before = flow.pane();
    let _ = <Two as Feature>::notice(&mut flow, &Notice::Left, &cx);
    assert_ne!(
        flow.pane(),
        before,
        "a flow put back to its start has a new pane"
    );
}

fn a_stick() -> faraday_port::storage::StickInfo {
    faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(faraday_text::Text::of("stick")),
        label: faraday_text::Text::of("stick"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }
}

/// Invariant: A stick is in the way of keys while storage is attached and while one is listed, and not when neither is.
/// Regression: The one answer reads only `attached`, so a stick the disk process lists after the kernel dropped it lets a key or a passphrase in.
/// Owner: app
#[test]
fn a_stick_is_in_when_attached_or_listed() {
    let attached = TestView::device().with_stick_attached();
    let listed = TestView::device().with_sticks_listed(vec![a_stick()]);
    let none = TestView::device();
    assert!(attached.ctx().view.facts.stick_in());
    assert!(listed.ctx().view.facts.stick_in());
    assert!(!none.ctx().view.facts.stick_in());
}

/// The lines a passphrase field draws for `view`, typing as the owner's screen gives it.
fn pass_field_lines(view: &TestView) -> Vec<String> {
    let state = faraday_pass_field::State::new(
        faraday_pass_field::Kind::Vault,
        faraday_pass_field::Where::Unlock,
    );
    let v = view.ctx().view;
    let read = state.read(
        faraday_pass_field::Which::First,
        v.facts.may_load_keys(),
        &v,
    );
    let model = crate::help::pass_model_keyed(
        read,
        |_| Press::Go,
        faraday_organisms::KeyFn::root(faraday_organisms::Typing::Private),
    );
    let content = Content(vec![faraday_organisms::content::Block::Pass(model)]);
    faraday_app_test::texts_of((800, 480), |ui| {
        let _ = faraday_organisms::content::draw(&content, ui, (0.0, 0.0, 640.0));
    })
}

/// Invariant: A passphrase field says it takes no typing while a stick is attached, in place of its content, and says nothing of it once the stick is out or while it only waits for the self-test.
/// Regression: The field is drawn off with a stick in and gives no reason, or says a stick is in when none is.
/// Owner: app
#[test]
fn a_passphrase_field_says_a_stick_stops_its_typing() {
    let line = faraday_strings::EN.vault_pass_stick_in;
    let stuck = pass_field_lines(&TestView::device().with_stick_attached());
    assert!(stuck.iter().any(|t| t == line), "{stuck:?}");
    for out in [
        TestView::device(),
        TestView::device().with_selftest_passed(),
    ] {
        let out = pass_field_lines(&out);
        assert!(!out.iter().any(|t| t == line), "{out:?}");
    }
}

/// The flow's rows as the fill makes them: whether each is the open one, and the rows under it.
fn rows_of(setup: u16, at: Step) -> Vec<(bool, usize)> {
    let mut flow = started(setup);
    let tv = TestView::device();
    let cx = tv.ctx();
    let _ = route::<Two>(&mut flow, FlowMsg::Open(at), &cx);
    tv.showing(|view, show| {
        crate::fill(&flow, view, show)
            .choice_rows()
            .iter()
            .map(|r| (r.current, r.subs.len()))
            .collect()
    })
}

/// Invariant: One row can stand for several steps: the rows of the others are not drawn, and the row is the open one while any of them is open.
/// Regression: A row per step of `steps()` however the flow words it, so a size row that stands for two later steps shows three.
/// Owner: app
#[test]
fn one_row_stands_for_several_steps() {
    assert_eq!(rows_of(0, Step::B).len(), 3);
    let merged = rows_of(ONE_ROW_FOR_A_AND_B, Step::B);
    assert_eq!(merged.len(), 2, "{merged:?}");
    assert!(merged[0].0, "the row of A and B is the open one at B");
    assert!(!merged[1].0);
}

/// Invariant: A step's rows under its own are filled onto its row, and press the step's row opens while another step is open, none while it is open.
/// Regression: The keys under a step dropped by the fill, or pressable while their own step is open.
/// Owner: app
#[test]
fn rows_under_a_step_are_filled_onto_its_row() {
    let elsewhere = rows_of(KEYS_UNDER_B, Step::A);
    assert_eq!(elsewhere.iter().map(|r| r.1).collect::<Vec<_>>(), [0, 1, 0]);
    let mut flow = started(KEYS_UNDER_B);
    let tv = TestView::device();
    let cx = tv.ctx();
    let live = |flow: &Flow<Two>| {
        tv.showing(|view, show| {
            crate::fill(flow, view, show).choice_rows()[1]
                .subs
                .iter()
                .map(|k| matches!(k.offered, faraday_organisms::Offered::Yes(_)))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(live(&flow), [true]);
    let _ = route::<Two>(&mut flow, FlowMsg::Open(Step::B), &cx);
    assert_eq!(live(&flow), [false]);
}

/// Invariant: The sheet of Your choices opens by its press, stays open through the flow's own messages, and shuts at the runner's next press and when the page is left.
/// Regression: The sheet left open after a row opened its step, or shut by a job's answer arriving, or never opened by the bar's press.
/// Owner: app
#[test]
fn the_sheet_of_your_choices_opens_and_every_way_out_shuts_it() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let shown = |flow: &Flow<Two>| {
        tv.showing(|view, show| crate::fill(flow, view, show).sheet().map(|s| s.open))
    };
    let mut flow = started(0);
    for left in [false, true] {
        let _ = route::<Two>(&mut flow, FlowMsg::ChoicesOpen, &cx);
        assert_eq!(shown(&flow), Some(true));
        let _ = route::<Two>(&mut flow, FlowMsg::Own(Own::Go), &cx);
        assert_eq!(
            shown(&flow),
            Some(true),
            "the flow's own message leaves it open"
        );
        if left {
            let _ = <Two as Feature>::notice(&mut flow, &Notice::Left, &cx);
        } else {
            let _ = route::<Two>(&mut flow, FlowMsg::Open(Step::B), &cx);
        }
        assert_eq!(shown(&flow), Some(false));
    }
}

/// Invariant: A step that declares its onward act a hold has the container's forward action filled as a hold, and one that does not has a button.
/// Regression: The fill ignored `onward_held`, so a held act's Continue was a plain button a tap or Enter could press.
/// Owner: app
#[test]
fn a_step_declares_its_onward_act_a_hold() {
    let tv = TestView::device();
    let held =
        tv.showing(|view, show| crate::fill(&started(HELD_ONWARD), view, show).forward_is_hold());
    let plain = tv.showing(|view, show| crate::fill(&started(0), view, show).forward_is_hold());
    assert!(held);
    assert!(!plain);
}
