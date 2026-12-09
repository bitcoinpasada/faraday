use faraday_kernel::session::{AddKey, Draw, Hold, KeyInput};
use faraday_kernel::settings::MotionStyle;
use faraday_kernel::{
    AtLock, Carried, Ctx, Effects, FactsChanged, Feature, Notice, Public, SampleAsk, View,
};

use crate::make::Make;
use crate::types::Card;
use crate::{CodexShares, Locked, Msg, Out, Press, State};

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
                // The session loads the key (a `Change`, as every way a key is added); the set
                // stays here, drawn, until the answer locks the flow.
                match state
                    .make()
                    .work()
                    .filter(|_| state.make().ready_to_lock())
                    .and_then(faraday_keys::WorkSet::key)
                {
                    Some(key) => Effects::none().change(
                        AddKey {
                            key: KeyInput::Codex32(key),
                            passphrase: None,
                        },
                        0u8,
                        |_, done| Msg::Loaded(done.map(Some)),
                    ),
                    None => Effects::none(),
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
            Msg::Press(press @ (Press::Roll | Press::StopRoll | Press::Reach(_))) => {
                if let Some(m) = worksheet(state, cx) {
                    m.five_press(&press, cx.view.clock.now_ms);
                }
                ask_five(state, cx)
            }
            Msg::Press(Press::Eye) => match cx.view.facts.no_stick().and_then(|f| state.eye(f)) {
                Some(gate) => Effects::none().out(Out::Reveal(gate)),
                None => Effects::none(),
            },
            Msg::Revealed(answer) => {
                state.revealed(answer);
                Effects::none()
            }
            // Done on the loaded key's Made card ends the flow: what it held is dropped.
            Msg::Press(Press::Next)
                if state.make().locked() && state.make().open() == Some(Card::Made) =>
            {
                state.reset();
                Effects::none().out(Out::Done)
            }
            Msg::Back => {
                state.step_back();
                Effects::none()
            }
            // Cancel puts the worksheet away: what it held is dropped, and wipes.
            Msg::Press(Press::Cancel) => {
                state.reset();
                Effects::none().out(Out::Cancelled)
            }
            Msg::Press(press) => act(state, &press, cx),
            Msg::Key(key) | Msg::Typed(Press::Key(key)) => {
                let hand = state.make().by_hand();
                if let Some(m) = worksheet(state, cx) {
                    m.key(cx.compute, key);
                }
                handed(state, hand)
            }
            Msg::Typed(Press::Face(face)) => {
                if let Some(m) = worksheet(state, cx) {
                    m.face(cx.compute, face);
                }
                Effects::none()
            }
            // A press that is not secret never arrives typed.
            Msg::Typed(_) => Effects::none(),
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
            // The sample asked for by Use a sample: kept, and put in where the entry still
            // offers it, as the press would have.
            Msg::Sample(set) => {
                if let Some(m) = worksheet(state, cx) {
                    m.put_demo(set);
                }
                if state.make().sample_offered_open() {
                    act(state, &Press::Sample, cx)
                } else {
                    Effects::none()
                }
            }
            // An answer that comes after the flow has locked or begun its work is dropped.
            Msg::Drawn(bytes) => {
                if let Ok(bytes) = bytes
                    && let Some(m) = worksheet(state, cx)
                {
                    m.suggest(bytes.expose());
                }
                Effects::none()
            }
            // An answer the roller no longer wants is dropped; with none to give it stops.
            Msg::Drew(answer) => {
                let now = cx.view.clock.now_ms;
                let reduced = reduced(cx);
                if let Some(m) = worksheet(state, cx) {
                    m.five_answered(
                        cx.compute,
                        now,
                        reduced,
                        answer.as_ref().ok().map(|b| &b.expose()[..]),
                    );
                }
                ask_five(state, cx)
            }
            Msg::Held => Effects::none(),
            Msg::Loaded(answer) => {
                match answer {
                    Ok(key) => {
                        if state.make().ready_to_lock() {
                            let made_here = state.make().given_kind().is_none();
                            state.lock_made();
                            // A set made here is held until its backup is done (`main`'s
                            // made-here mark); one typed in or corrected is not.
                            if let (Some(key), true) = (key, made_here) {
                                let (k, n) = state.make().k_n();
                                let locked = Locked {
                                    key,
                                    identifier: state.make().identifier(),
                                    k,
                                    n,
                                    length: state.make().length().chars(),
                                };
                                return Effects::none()
                                    .change(Hold(key), false, |_, ()| Msg::Held)
                                    .out(Out::Locked(locked));
                            }
                        }
                    }
                    Err(refusal) => state.refused(refusal),
                }
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match notice {
            // What was entered is dropped however the flow was left (A13).
            Notice::Left => state.reset(),
            // The sheets are masked and the code put away; what was entered stays.
            Notice::Hide => state.hide(),
            // The dice tumble and land as time goes on.
            Notice::Facts(FactsChanged::Time) => {
                let now = cx.view.clock.now_ms;
                let reduced = reduced(cx);
                let landed =
                    worksheet(state, cx).is_some_and(|m| m.five_tick(cx.compute, now, reduced));
                let fx = ask_five(state, cx);
                return if landed { fx.shown() } else { fx };
            }
            Notice::Facts(
                FactsChanged::Sticks
                | FactsChanged::Display
                | FactsChanged::Cameras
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
                | Press::Roll
                | Press::StopRoll
                | Press::Reach(_)
                | Press::Face(_)
                | Press::Key(_)
                | Press::Sample
                | Press::Cancel,
            )
            | Msg::Key(_)
            | Msg::Typed(_)
            | Msg::Back
            | Msg::Begin(_)
            | Msg::Given { .. }
            | Msg::Sample(_)
            | Msg::Drawn(_)
            | Msg::Drew(_)
            | Msg::Loaded(_)
            | Msg::Revealed(_)
            | Msg::Held => None,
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
    if view.facts.stick_in() {
        return Some(Refusal::Stick);
    }
    None
}

/// A press the flow takes itself.
fn act(state: &mut State, press: &Press, cx: &Ctx<'_>) -> Fx {
    let hand = state.make().by_hand();
    if let Some(m) = worksheet(state, cx) {
        m.act(cx.compute, press);
    }
    handed(state, hand)
}

/// The worksheet to change, with the proof that no stick is in: none with one, so no roll, typed
/// character, draw or press changes it (SECURITY-MODEL, "A stick plugged in while a vault is
/// open").
fn worksheet<'a>(state: &'a mut State, cx: &Ctx<'_>) -> Option<&'a mut Make> {
    let free = cx.view.facts.no_stick()?;
    Some(state.make_mut(free))
}

/// The Entropy card's Continue on shares made by hand hands over to Add a key, once.
fn handed(state: &State, was: bool) -> Fx {
    if state.make().by_hand() && !was {
        Effects::none().out(Out::ByHand)
    } else {
        Effects::none()
    }
}

/// The roller's draw of 32 bytes, asked once while it waits for one.
fn ask_five(state: &mut State, cx: &Ctx<'_>) -> Fx {
    if !state.make().five_wants_draw() {
        return Effects::none();
    }
    let Some(m) = worksheet(state, cx) else {
        return Effects::none();
    };
    m.five_asked();
    Effects::none().change(
        Draw {
            what: "codex32 dice roller",
            n: 32,
        },
        0u8,
        |_, answer| Msg::Drew(answer),
    )
}

/// Whether Reduce motion is on: Off chosen, or in force where none was.
fn reduced(cx: &Ctx<'_>) -> bool {
    let external = cx.view.facts.display.external;
    cx.view.settings.appearance.motion_in_force(external) == MotionStyle::Off
}
