use faraday_kernel::Never;
use faraday_kernel::{Carried, Ctx, Effects, Feature, FrameSheet, View, ViewOrder};

use crate::{Msg, Out, Press, READING, StarterGuide, State, TARGET, reading};

impl Feature for StarterGuide {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State { open: None }, Effects::none())
    }

    fn update(state: &mut State, msg: Msg, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            // Only a guide there is opens; any other id leaves the page as it is.
            Msg::Press(Press::Read(id)) | Msg::Show(id) => {
                if reading(id.as_str()).is_none() {
                    return Effects::none();
                }
                // The text starts at the top, or at the section a `<place>.<part>` id names.
                let part = id.as_str().contains('.');
                state.open = Some(id);
                let fx = Effects::none().view(ViewOrder::Top(READING));
                let fx = if part {
                    fx.view(ViewOrder::Reveal(TARGET))
                } else {
                    fx
                };
                fx.out(Out::Front(Some(FrameSheet::Guide)))
            }
            Msg::Press(Press::Close) => {
                state.open = None;
                Effects::none().out(Out::TakeOut(FrameSheet::Guide))
            }
        }
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}
