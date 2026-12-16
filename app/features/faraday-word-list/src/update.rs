use faraday_kernel::Never;
use faraday_kernel::{Allow, Carried, Ctx, Effects, Feature, FrameSheet, View, ViewOrder};

use crate::{Msg, Out, Press, SCROLL, State, TARGET, WordList};

type Fx = Effects<Msg, Out>;

/// The rows scroll to the top, and to the word marked where there is one: the follow flag.
fn follow(state: &State) -> Fx {
    let fx = Effects::none().view(ViewOrder::Top(SCROLL));
    if state.mark().is_some() {
        fx.view(ViewOrder::Reveal(TARGET))
    } else {
        fx
    }
}

fn close(state: &mut State) -> Fx {
    if !state.open() {
        return Effects::none();
    }
    state.close();
    Effects::none().out(Out::Front(None))
}

impl Feature for WordList {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Fx) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, _cx: &Ctx<'_>) -> Fx {
        match msg {
            Msg::Open(k, mark) => {
                if !state.open_on(k, mark) {
                    return Effects::none();
                }
                follow(state).out(Out::Front(Some(FrameSheet::WordList)))
            }
            Msg::Press(Press::List(k)) => {
                if state.show_list(k) {
                    follow(state)
                } else {
                    Effects::none()
                }
            }
            Msg::Press(Press::Mark(i)) => {
                state.mark_at(i);
                Effects::none()
            }
            Msg::Press(Press::Focus) | Msg::Taken => Effects::none(),
            Msg::Press(Press::Close) | Msg::Cancel => close(state),
            Msg::Typed(c) => {
                if state.type_char(c) {
                    follow(state)
                } else {
                    Effects::none()
                }
            }
            Msg::Erase => {
                if state.erase() {
                    follow(state)
                } else {
                    Effects::none()
                }
            }
        }
    }

    fn allow(msg: &Msg) -> Allow {
        match msg {
            // Looking a word up asks nothing of the person's keys or the machine: it passes in
            // Practice and while a job runs.
            Msg::Press(_)
            | Msg::Open(..)
            | Msg::Typed(_)
            | Msg::Erase
            | Msg::Cancel
            | Msg::Taken => {
                Allow::ALWAYS
            }
        }
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}
