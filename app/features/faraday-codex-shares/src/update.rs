use faraday_kernel::session::{AddKey, Draw, Hold, KeyInput};
use faraday_kernel::{AtLock, Carried, Ctx, Effects, Feature, Notice, Public, SampleAsk, View};

use crate::make::Make;
use crate::types::Card;
use crate::{CodexShares, Leaves, Locked, Msg, Out, Press, State};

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
        // Under the ask nothing of the worksheet takes a press or a key.
        if state.asking()
            && matches!(&msg, Msg::Key(_) | Msg::Typed(_) | Msg::Press(_))
            && !matches!(&msg, Msg::Press(Press::Discard | Press::Keep))
        {
            return Effects::none();
        }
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
                            // The key says what the strings typed in carry (`docs/CODEX32.md` §8.4).
                            key: KeyInput::Codex32(key).marked(state.make().mark()),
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
            Msg::Back | Msg::Leave if state.asking() => {
                state.keep();
                Effects::none()
            }
            Msg::Back => {
                state.step_back();
                Effects::none()
            }
            Msg::Leave => {
                state.leave(Leaves::Back);
                Effects::none()
            }
            // Cancel puts the worksheet away: what it held is dropped, and wipes. Entries are
            // asked about first (`main`'s `flow_cancel`).
            Msg::Press(Press::Cancel) => {
                if state.leave(Leaves::Cancel) {
                    Effects::none().out(Out::Cancelled)
                } else {
                    Effects::none()
                }
            }
            Msg::Press(Press::Discard) => match state.sure() {
                Some(Leaves::Cancel) => Effects::none().out(Out::Cancelled),
                Some(Leaves::Back) | None => Effects::none(),
            },
            Msg::Press(Press::Keep) => {
                state.keep();
                Effects::none()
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
                rest_n,
                begin,
            } => {
                let mut make = Make::given(kind, strings, mark, begin);
                if rest_n > 0 {
                    make.rest_of(rest_n);
                }
                state.put(make);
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
            Msg::Held => Effects::none(),
            Msg::Loaded(answer) => {
                match answer {
                    Ok(key) => {
                        if state.make().ready_to_lock() {
                            let made_here = state.make().given_kind().is_none();
                            state.lock_made();
                            // The set's facts go to the wallet it was begun for, whichever way it
                            // came. A set made here is also held until its backup is done
                            // (`main`'s made-here mark); one typed in or corrected is not.
                            if let Some(key) = key {
                                let (k, n) = state.make().k_n();
                                let locked = Locked {
                                    key,
                                    identifier: state.make().identifier(),
                                    k,
                                    n,
                                    length: state.make().length().chars(),
                                };
                                let fx = Effects::none().out(Out::Locked(locked));
                                return if made_here {
                                    fx.change(Hold(key), false, |_, ()| Msg::Held)
                                } else {
                                    fx
                                };
                            }
                        }
                    }
                    Err(refusal) => state.refused(refusal),
                }
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Fx {
        // The sheets are masked and the code put away; what was entered stays. Nothing else: a
        // page left keeps what was given until a lock, and the runtime's hide takes it off the
        // screen (A13), as the default `notice` does.
        if matches!(notice, Notice::Hide) {
            state.hide();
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
                | Press::Identifier
                | Press::IdentifierKey(_)
                | Press::Way(_)
                | Press::Tab(_)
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
                | Press::Face(_)
                | Press::Key(_)
                | Press::Sample
                | Press::Cancel
                | Press::Discard
                | Press::Keep,
            )
            | Msg::Key(_)
            | Msg::Typed(_)
            | Msg::Back
            | Msg::Leave
            | Msg::Begin(_)
            | Msg::Given { .. }
            | Msg::Sample(_)
            | Msg::Drawn(_)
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
        Effects::none().out(Out::ByHand(state.make().k_n().1))
    } else {
        Effects::none()
    }
}
