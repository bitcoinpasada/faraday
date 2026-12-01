use faraday_kernel::session::Draw;
use faraday_kernel::{
    AtLock, Carried, Ctx, Effects, FactsChanged, Feature, Notice, Public, SampleAsk, View,
};

use crate::make::Make;
use crate::{CodexShares, Msg, Out, Press, State};

/// What the Lock in press is refused for, before `update` sees it (`main`'s `keygen_codex32_lock`:
/// no key is accepted before the self-test passes, nor with a stick in the way, and only a set
/// whole on Strings made is loaded).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The set is not whole, or Strings made is not open, or the key is loaded already.
    NotReady,
    /// The self-test has not passed.
    SelfTest,
    /// A stick is in the way.
    Stick,
}

type Fx = Effects<Msg, Out>;

/// What Suggest's draw is for, and how many bytes it takes.
const DRAW_WHAT: &str = "codex32 identifier";
const DRAW_LEN: usize = 32;

impl Feature for CodexShares {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Fx) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Fx {
        match msg {
            Msg::Press(Press::Suggest) => {
                if state.make().suggest_draws() {
                    Effects::none().change(
                        Draw {
                            what: DRAW_WHAT,
                            n: DRAW_LEN,
                        },
                        0u8,
                        |_, bytes| Msg::Drawn(bytes),
                    )
                } else {
                    Effects::none()
                }
            }
            Msg::Press(Press::Lock) => {
                if state.make().ready_to_lock() {
                    Effects::none().out(Out::LockIn)
                } else {
                    Effects::none()
                }
            }
            Msg::Press(Press::Sample) => {
                if state.make().demo() {
                    act(state, &Press::Sample, cx)
                } else if state.make().sample_offered_open() {
                    Effects::none().out(Out::Sample(SampleAsk::Codex32))
                } else {
                    Effects::none()
                }
            }
            Msg::Press(press) => act(state, &press, cx),
            Msg::Key(key) => {
                let hand = state.make().by_hand();
                state.make_mut().key(cx.compute, key);
                handed(state, hand)
            }
            Msg::Roll(face) => {
                state.make_mut().face(cx.compute, face);
                Effects::none()
            }
            Msg::Begin(begin) => {
                state.begin(begin);
                Effects::none()
            }
            Msg::Given {
                kind,
                strings,
                mark,
                begin,
            } => {
                state.put(Make::given(kind, strings, mark, begin));
                Effects::none()
            }
            Msg::Sample(set) => {
                state.make_mut().put_demo(set);
                Effects::none()
            }
            // An answer that comes after the flow has locked or begun its work is dropped.
            Msg::Drawn(bytes) => {
                if let Ok(bytes) = bytes {
                    state.make_mut().suggest(bytes.expose());
                }
                Effects::none()
            }
            Msg::Loaded(answer) => {
                match answer {
                    Ok(()) => {
                        if state.make().ready_to_lock() {
                            state.make_mut().set_locked();
                        }
                    }
                    Err(refusal) => state.make_mut().refused(refusal),
                }
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Fx {
        match notice {
            // What was entered is dropped however the flow was left (A13).
            Notice::Left => *state = State::new(),
            // The sheets are masked and the code put away; what was entered stays.
            Notice::Hide => state.hide(),
            Notice::Facts(
                FactsChanged::Sticks
                | FactsChanged::Display
                | FactsChanged::Cameras
                | FactsChanged::Time
                | FactsChanged::Downloads
                | FactsChanged::System,
            )
            | Notice::Shared(_)
            | Notice::LockStopped => {}
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Lock) => lock_refusal(state, view),
            Msg::Press(
                Press::Card(_)
                | Press::Next
                | Press::Length(_)
                | Press::Split(_)
                | Press::K(_)
                | Press::N(_)
                | Press::Suggest
                | Press::Way(_)
                | Press::Tab(_)
                | Press::TabStep(_)
                | Press::View(_)
                | Press::Panel(_)
                | Press::Cell(_)
                | Press::CellClose
                | Press::CellStep(_)
                | Press::Qr
                | Press::Skip
                | Press::Check
                | Press::Eye
                | Press::Faces(_)
                | Press::DiceSheet
                | Press::Colour(_)
                | Press::Sample,
            )
            | Msg::Key(_)
            | Msg::Roll(_)
            | Msg::Begin(_)
            | Msg::Given { .. }
            | Msg::Sample(_)
            | Msg::Drawn(_)
            | Msg::Loaded(_) => None,
        }
    }
}

/// Why Lock in is refused now.
fn lock_refusal(state: &State, view: &View<'_>) -> Option<Refusal> {
    if !state.make().ready_to_lock() {
        return Some(Refusal::NotReady);
    }
    if !matches!(view.facts.selftest, faraday_kernel::SelfTest::Passed) {
        return Some(Refusal::SelfTest);
    }
    if view.facts.sticks.attached || !view.facts.sticks.listed.is_empty() {
        return Some(Refusal::Stick);
    }
    None
}

/// A press the flow takes itself.
fn act(state: &mut State, press: &Press, cx: &Ctx<'_>) -> Fx {
    let hand = state.make().by_hand();
    state.make_mut().act(cx.compute, press);
    handed(state, hand)
}

/// The Entropy card's Continue on shares made by hand hands over to Add a key, once.
fn handed(state: &State, was: bool) -> Fx {
    if state.make().by_hand() && !was {
        Effects::none().out(Out::ByHand)
    } else {
        Effects::none()
    }
}
