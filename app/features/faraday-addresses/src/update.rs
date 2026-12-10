use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};

use crate::explore;
use crate::{Addresses, Msg, Out, Press, State};

/// Why a message is refused before `update` sees it. None is: a control the page cannot use is
/// not drawn, and a press that arrives anyway does nothing.
#[derive(Public)]
pub enum Refusal {}

/// What a note tells the person.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// The file is no longer held.
    FileGone,
}

type Fx = Effects<Msg, Out>;

impl Feature for Addresses {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Fx) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Fx {
        match msg {
            Msg::Press(Press::Explore(p)) => explore::update::press(state, p, cx),
            Msg::PathField(m) => explore::update::path_field(state, m, cx),
            Msg::QueryField(m) => explore::update::query_field(state, m, cx),
            Msg::ExploreClipboard(ticket, answer) => {
                explore::update::clipboard(state, cx, ticket, answer)
            }
            Msg::Found(ticket, step) => explore::update::found(state, cx, ticket, step),
            Msg::Made(ticket, done) => explore::update::made(state, cx, ticket, done),
            Msg::Revealed(answer) => explore::update::revealed(state, cx, answer),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Fx {
        match notice {
            // A page left drops Explore's asks and ends a search under way.
            Notice::Left => {
                if state.explore_mut().left_page() {
                    return Effects::none().stop(explore::find::FIND);
                }
                Effects::none()
            }
            Notice::Hide => {
                state.explore_mut().shown_mut().clear();
                Effects::none()
            }
            Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => Effects::none(),
        }
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}
