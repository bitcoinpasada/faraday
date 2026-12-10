//! The one gate's own refusals (A26, A32): a press a feature marks is drawn refused and refused
//! with the one line, in Practice and while the feature is busy, and a feature's default notice.

use faraday_app_test::{TestView, seen, with_show};
use faraday_kernel::{
    Allow, Carried, Ctx, Effects, Feature, Line, Message, Never, Notice, View, plain_at_lock, route,
};
use faraday_organisms::{Drawn, Offered, Pressed};

use crate::offer;

#[derive(Clone, PartialEq, Debug, Pressed)]
enum Press {
    Make,
    Look,
}

#[derive(Message)]
enum Msg {
    Make,
    Look,
}

struct Toy;

struct State {
    made: u8,
    busy: bool,
    shown: bool,
}

plain_at_lock!(State);

impl Feature for Toy {
    type State = State;
    type Msg = Msg;
    type Out = Never;
    type Refusal = Never;

    fn start(_: &mut Carried, _: &Ctx<'_>) -> (State, Effects<Msg, Never>) {
        let state = State {
            made: 0,
            busy: false,
            shown: true,
        };
        (state, Effects::none())
    }

    fn update(state: &mut State, msg: Msg, _: &Ctx<'_>) -> Effects<Msg, Never> {
        match msg {
            Msg::Make => state.made += 1,
            Msg::Look => state.shown = !state.shown,
        }
        Effects::none()
    }

    fn allow(msg: &Msg) -> Allow {
        match msg {
            Msg::Make => Allow::NOT_IN_PRACTICE_NOR_BUSY,
            Msg::Look => Allow::ALWAYS,
        }
    }

    fn busy(state: &State) -> bool {
        state.busy
    }

    fn refuses(_: &State, _: &Msg, _: &View<'_>) -> Option<Never> {
        None
    }
}

fn started(view: &TestView) -> State {
    Toy::start(&mut Carried::empty(), &view.ctx()).0
}

/// What a press on `press` does as the person makes it: how it is drawn, then the line it is
/// refused with through the gate, if any.
fn pressed(
    state: &mut State,
    view: &TestView,
    msg: Msg,
    press: Press,
) -> (Offered<Press>, Option<String>) {
    let cx = view.ctx();
    let drawn = offer::<Press, Toy>(state, &msg, press, &cx.view);
    let fx = seen(route::<Toy>(state, msg, &cx));
    let line = fx.refused.first().map(|n| {
        with_show(|show| match n.words(show) {
            Line::Fixed(t) => t.to_string(),
            Line::Filled(t) => t.as_str().to_string(),
        })
    });
    (drawn, line)
}

/// Invariant: In Practice a press its feature marks not in Practice is drawn dimmed and a press on it says it is not available in Practice and does nothing; an unmarked press is drawn and taken; on the device the marked press is taken.
/// Regression: Each feature checked Practice for itself, and one that forgot made a secret in Practice.
/// Owner: app
#[test]
fn a_press_marked_not_in_practice_is_refused_there_with_the_one_line() {
    let demo = TestView::demo();
    let mut state = started(&demo);
    let (drawn, line) = pressed(&mut state, &demo, Msg::Make, Press::Make);
    assert_eq!(drawn, Offered::Refused(Press::Make, Drawn::Dimmed));
    assert_eq!(line.as_deref(), Some(faraday_strings::EN.practice_refused));
    assert_eq!(state.made, 0, "the refused press did nothing");
    let (drawn, line) = pressed(&mut state, &demo, Msg::Look, Press::Look);
    assert_eq!((drawn, line), (Offered::Yes(Press::Look), None));
    assert!(!state.shown, "the unmarked press was taken");
    let device = TestView::device();
    let (drawn, line) = pressed(&mut state, &device, Msg::Make, Press::Make);
    assert_eq!((drawn, line), (Offered::Yes(Press::Make), None));
    assert_eq!(state.made, 1);
}

/// Invariant: While the feature is busy a press it marks not while busy is drawn dimmed and a press on it says to wait and does nothing; once it is not busy the press is taken, and an unmarked press is taken throughout.
/// Regression: A second press during a running job started a second one whose answer replaced the first.
/// Owner: app
#[test]
fn a_press_marked_not_while_busy_waits_for_the_feature() {
    let device = TestView::device();
    let mut state = started(&device);
    state.busy = true;
    let (drawn, line) = pressed(&mut state, &device, Msg::Make, Press::Make);
    assert_eq!(drawn, Offered::Refused(Press::Make, Drawn::Dimmed));
    assert_eq!(
        line.as_deref(),
        Some(faraday_strings::EN.flow_refused_running)
    );
    assert_eq!(state.made, 0, "the refused press did nothing");
    let (_, line) = pressed(&mut state, &device, Msg::Look, Press::Look);
    assert_eq!(line, None, "the eye passes while busy");
    state.busy = false;
    let (drawn, line) = pressed(&mut state, &device, Msg::Make, Press::Make);
    assert_eq!((drawn, line), (Offered::Yes(Press::Make), None));
    assert_eq!(state.made, 1);
}

/// Invariant: A feature that writes no `notice` keeps what it holds at every notice: a page left and a hide change nothing of its own, so what it made is there when the page comes back.
/// Regression: Each feature listed every notice to ignore it, and one that dropped a notice arm by mistake lost what the person made on a page left.
/// Owner: app
#[test]
fn the_default_notice_keeps_what_a_feature_holds() {
    let device = TestView::device();
    let cx = device.ctx();
    let mut state = started(&device);
    let _ = route::<Toy>(&mut state, Msg::Make, &cx);
    for notice in [Notice::Left, Notice::Hide, Notice::LockStopped] {
        let fx = seen(Toy::notice(&mut state, &notice, &cx));
        assert!(fx.order.is_empty(), "the default answers nothing");
    }
    assert_eq!(state.made, 1, "what was made is kept");
    assert!(state.shown);
}
