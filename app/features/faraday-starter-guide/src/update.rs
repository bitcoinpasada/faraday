use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};
use faraday_port::Text;

use crate::{Msg, Out, PLACES, Press, StarterGuide, State};

/// Why a message is refused before `update` sees it. A guide page is always there to read.
#[derive(Public)]
pub enum Refusal {}

impl Feature for StarterGuide {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State { open: None }, Effects::none())
    }

    fn update(state: &mut State, msg: Msg, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(Press::Open(i)) => {
                state.open = PLACES.get(usize::from(i)).map(|p| Text::of(p));
            }
            Msg::Press(Press::Close) => state.open = None,
            // Only a page the guide carries opens; any other place leaves the list.
            Msg::Show(place) => {
                state.open = faraday_guide::guide_page(place.as_str()).map(|_| place);
            }
        }
        Effects::none()
    }

    fn notice(_state: &mut State, _notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}
