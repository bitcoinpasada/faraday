use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};
use faraday_port::host::{Open, Openable};

use crate::{Msg, Out, Press, State, Transfer};

/// Why a message is refused before `update` sees it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// This computer opens no folder for the app.
    NoOpen,
    /// The text is empty, or its check refuses it: it is not shown as a code.
    NotShown,
}

impl Feature for Transfer {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Field(m) => field(state, m, cx),
            Msg::Typed(typed) => field(state, faraday_text_field::Msg::Key(typed.key), cx),
            Msg::Press(Press::Clear) => field(state, faraday_text_field::Msg::Clear, cx),
            Msg::Press(Press::Show) => {
                state.show(cx.compute);
                Effects::none()
            }
            Msg::Press(Press::Hide) => {
                state.hide_code();
                Effects::none()
            }
            Msg::Press(Press::OpenFolder) => {
                Effects::none().ask(Open(Openable::Downloads), (), |(), r| {
                    Msg::Opened(r.is_ok())
                })
            }
            // The field's presses reach `update` as the field's own messages (`From<Press>`).
            Msg::Press(Press::Field(_) | Press::Typing(_)) | Msg::Opened(_) => Effects::none(),
        }
    }

    /// Leaving Transfer clears the text, as `main`'s Demo did; Hide puts its code away.
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Left => field(state, faraday_text_field::Msg::Clear, cx),
            Notice::Hide => {
                state.hide_code();
                Effects::none()
            }
            Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => Effects::none(),
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::OpenFolder) if !view.facts.abilities.opens => Some(Refusal::NoOpen),
            Msg::Press(Press::Show) if !state.sendable() => Some(Refusal::NotShown),
            _ => None,
        }
    }
}

/// Costs the text check. A message for the field: the part takes it; where it can change the
/// text (a key, Clear, a fill), the text's check is worked out again and its code goes.
fn field(state: &mut State, m: faraday_text_field::Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let retext = matches!(
        m,
        faraday_text_field::Msg::Key(_)
            | faraday_text_field::Msg::Clear
            | faraday_text_field::Msg::Fill(_)
    );
    let _ = faraday_text_field::update(state.text_mut(), m, cx);
    if retext {
        state.changed(cx.compute);
    }
    Effects::none()
}
