use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};

use crate::kept::{KEPT, Kept};
use crate::{BackupsList, Msg, Out, Press, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {}

impl Feature for BackupsList {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    /// The records the previous process kept; none of the RAM-only parts.
    fn start(carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let mut state = State::new();
        if let Some(kept) = carried.take::<Kept>(KEPT) {
            state.area_mut().set_records(kept.records());
        }
        (state, Effects::none())
    }

    fn update(state: &mut State, msg: Msg, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(Press::Choose(at)) => {
                state.area_mut().set_at(at);
                Effects::none()
            }
            Msg::Press(Press::Make) => Effects::none().out(Out::CreateWallet),
            Msg::Press(Press::Restore) => Effects::none().out(Out::RestoreWallet),
        }
    }

    /// Nothing the shared owners say changes a record: an id the session no longer holds is kept.
    fn notice(_state: &mut State, _notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }

    fn carry(state: &mut State, into: &mut Carried) {
        into.put(KEPT, &Kept::of(state.area().records()));
    }
}
