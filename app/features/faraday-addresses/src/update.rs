use faraday_kernel::Never;
use faraday_kernel::session;
use faraday_kernel::shared::Changed;
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};

use crate::explore;
use crate::{Addresses, Msg, Out, Press, State};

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
    type Refusal = Never;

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

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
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
            // The key explored left the session: Explore goes on with the first one loaded.
            Notice::Shared(Changed::Session(session::Changed::KeyGone(_)))
                if state.explore_mut().key_gone(cx.view.session.keys()) =>
            {
                explore::update::settle(state, cx)
            }
            // The first key came while Explore was held open with none.
            Notice::Shared(Changed::Session(session::Changed::KeyCame(_))) => {
                explore::update::key_came(state, cx)
            }
            Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => Effects::none(),
        }
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}
