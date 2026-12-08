use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, Route, View, route};

use crate::{CheckFlow, Messages, Msg, Out, Page, SignFlow, State};

/// Why a message is refused before `update` sees it: each flow's own refusals are noted by
/// `route` on that flow, so none is the feature's.
#[derive(Public)]
pub enum Refusal {}

impl Feature for Messages {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let (sign, _) = <SignFlow as Feature>::start(carried, cx);
        let (check, _) = <CheckFlow as Feature>::start(carried, cx);
        (
            State {
                page: Page::Message,
                sign,
                check,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Sign(m) => {
                state.page = Page::Message;
                route::<SignFlow>(&mut state.sign, m, cx).lift(Msg::Sign, Route::Up)
            }
            Msg::Check(m) => {
                state.page = Page::CheckMessage;
                route::<CheckFlow>(&mut state.check, m, cx).lift(Msg::Check, Route::Up)
            }
            Msg::Show(page) => {
                state.page = page;
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let sign = <SignFlow as Feature>::notice(&mut state.sign, notice, cx);
        let check = <CheckFlow as Feature>::notice(&mut state.check, notice, cx);
        sign.lift(Msg::Sign, Route::Up)
            .and(check.lift(Msg::Check, Route::Up))
    }

    /// The signed files Sign a message noted, so a file held for its key's backup stays held.
    fn carry(state: &mut State, into: &mut Carried) {
        <SignFlow as Feature>::carry(&mut state.sign, into);
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}
