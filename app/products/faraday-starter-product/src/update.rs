use faraday_kernel::{
    Carried, Ctx, Effects, End, Feature, Holder, Never, Notice, Route, Top, View, route,
};
use faraday_port::system::PrepareDemoSticks;
use faraday_starter::Page;

use crate::{Msg, Outside, StarterApp};

/// The one child that holds the camera outside the scope: the Starter's composite.
const STARTER: Holder = Holder(0);

/// What the composite tells the frame: its pages, its sheets, its camera; a top message goes up.
fn starter_out(out: faraday_starter::Out) -> Route<Msg, Top> {
    use faraday_starter::Out as S;
    match out {
        S::Open(page) => Route::To(Msg::Open(page)),
        S::Leave(_) => Route::To(Msg::Leave),
        S::Camera(on) => Route::To(Msg::Camera(on)),
        S::Front(sheet) => Route::To(Msg::Front(sheet)),
        S::TakeOut(sheet) => Route::To(Msg::TakeOut(sheet)),
        S::Top(top) => Route::Up(top),
    }
}

/// Whether a page is Faraday Demo's, which closing the lock scope drops from the way back.
fn is_demo(page: &Page) -> bool {
    *page == Page::Demo
}

/// Turns the page, and tells the composite when the Start page comes to the screen or leaves it,
/// whichever way it was opened (`docs/STARTER.md` §6.2), and when Transfer is left.
fn turn(
    state: &mut StarterApp,
    cx: &Ctx<'_>,
    page: impl FnOnce(&mut StarterApp),
) -> Effects<Msg, Top> {
    let was = state.frame.nav().shown();
    page(state);
    let now = state.frame.nav().shown();
    let told = match (was, now) {
        (was, now) if was == now => return Effects::none(),
        (_, Page::Start) => faraday_starter::Msg::StartShown,
        (Page::Start, _) => faraday_starter::Msg::StartLeft,
        (Page::Transfer, _) => faraday_starter::Msg::TransferLeft,
        _ => return Effects::none(),
    };
    Outside::update(state, Msg::Starter(told), cx)
}

impl Feature for Outside {
    type State = StarterApp;
    type Msg = Msg;
    type Out = Top;
    type Refusal = Never;

    /// The composite starts on Home; what its children ask at start (Home's BitLocker read)
    /// goes out with it.
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (StarterApp, Effects<Msg, Top>) {
        let (starter, fx) = <faraday_starter::Starter as Feature>::start(carried, cx);
        (StarterApp::new(starter), fx.lift(Msg::Starter, starter_out))
    }

    fn update(state: &mut StarterApp, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Top> {
        match msg {
            Msg::Starter(m) => route::<faraday_starter::Starter>(&mut state.starter, m, cx)
                .lift(Msg::Starter, starter_out),
            // The top app bar's back arrow is the frame's, as the Back key is.
            Msg::Press(faraday_starter::Press::Back) => Self::update(state, Msg::Back, cx),
            // The window's close button is the window's own close.
            Msg::Press(faraday_starter::Press::Close) => Self::update(state, Msg::Close, cx),
            // A press the app routes puts the ⋮'s menu away before it acts (06 §4.5).
            Msg::Press(press) => {
                state.frame.take_menus();
                Self::update(state, Msg::Starter(press.into()), cx)
            }
            // Faraday Demo opens as the lock scope once its sticks are prepared (06 §2): the
            // scope is built by the runtime on `Top::Open`.
            Msg::Open(Page::Demo) if !state.demo => {
                Effects::none().ask(PrepareDemoSticks, (), |(), r| Msg::Sticks(r))
            }
            Msg::Open(page) => turn(state, cx, |state| {
                state.frame.nav_mut().open(page);
            }),
            Msg::Sticks(Ok(())) => {
                state.demo = true;
                turn(state, cx, |state| {
                    state.frame.nav_mut().open(Page::Demo);
                })
                .out(Top::Open)
            }
            // The sticks could not be prepared: Home stays, and the Demo does not open.
            Msg::Sticks(Err(_)) => Effects::none(),
            Msg::Front(sheet) => {
                state.frame.front(sheet);
                Effects::none()
            }
            Msg::TakeOut(sheet) => {
                state.frame.take_out(sheet);
                Effects::none()
            }
            Msg::Camera(on) => {
                state.frame.hold_camera(on.then_some(STARTER));
                Effects::none()
            }
            Msg::Back => {
                if !state.frame.sheets().is_empty() {
                    state.frame.front(None);
                    Effects::none()
                } else if matches!(state.frame.nav().shown(), Page::Make(_)) {
                    // The make flow's own Back: a step back, refused while a write runs, and its
                    // end at its first step or at Done.
                    Self::update(state, Msg::Starter(faraday_starter::Msg::Back), cx)
                } else {
                    turn(state, cx, |state| {
                        state.frame.nav_mut().back();
                    })
                }
            }
            // Over the make flow the forward button opens again the step Back left; elsewhere it
            // is the frame's way forward.
            Msg::Forward if matches!(state.frame.nav().shown(), Page::Make(_)) => {
                Self::update(state, Msg::Starter(faraday_starter::Msg::Forward), cx)
            }
            Msg::Forward => turn(state, cx, |state| {
                state.frame.nav_mut().forward();
            }),
            Msg::Leave => turn(state, cx, |state| {
                state.frame.nav_mut().leave();
            }),
            // The window's close ends the Starter from outside the scope, which ends the process
            // (06 §2).
            // A write under way is not ended by it: the flow says so and ends the Starter when the
            // write ends.
            Msg::Close if state.starter.writing() => {
                Self::update(state, Msg::Starter(faraday_starter::Msg::Closing), cx)
            }
            Msg::Close => Effects::none().out(Top::End(End::Quit)),
        }
    }

    /// `Left` is the runtime's word that the lock scope closed (05 §7.9): the Demo's pages leave
    /// the way back and Home shows. Every other notice goes to the composite.
    fn notice(state: &mut StarterApp, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Top> {
        match notice {
            Notice::Left => {
                state.demo = false;
                if state.demo_shown() {
                    state.frame.nav_mut().open(Page::Home);
                }
                state.frame.nav_mut().drop_where(is_demo);
                Effects::none()
            }
            _ => <faraday_starter::Starter as Feature>::notice(&mut state.starter, notice, cx)
                .lift(Msg::Starter, starter_out),
        }
    }

    /// The frame refuses nothing itself: the composite's children refuse what they refuse.
    fn refuses(_state: &StarterApp, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}
