use faraday_kernel::Never;
use faraday_kernel::{Carried, Ctx, Effects, Feature, View};

use crate::{Home, Msg, Out, Press, State};

impl Feature for Home {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            // The session answers a press on its pane's rows with nothing (04 §12.4).
            Msg::Press(Press::Session(_)) => Effects::none(),
            Msg::Press(Press::Start) => Effects::none().out(Out::Start),
            Msg::Press(Press::Make) => Effects::none().out(Out::CreateWallet),
            Msg::Press(Press::Restore) => Effects::none().out(Out::RestoreWallet),
            Msg::Press(Press::SpendBackup) => Effects::none().out(Out::SpendBackup),
            Msg::Press(Press::Tips) => Effects::none().out(Out::Tips),
            Msg::Press(Press::Sign(file)) => Effects::none().out(Out::SignPsbt(file)),
            Msg::Press(Press::FinishBackup(key)) => Effects::none().out(Out::FinishBackup(key)),
            Msg::Press(Press::Place(place)) => Effects::none().out(Out::Place(place)),
            Msg::Press(Press::Guide) => Effects::none().out(Out::Guide),
            Msg::Press(Press::Lock) => Effects::none().out(Out::Lock),
            Msg::Press(Press::PowerOff) => Effects::none().out(Out::PowerOff),
            Msg::Press(Press::Scan) => Effects::none().out(Out::Scan),
            Msg::FlowShown(going) => {
                state.flow_shown(going, true);
                Effects::none()
            }
            Msg::FlowHidden(going) => {
                state.flow_shown(going, false);
                Effects::none()
            }
        }
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}

#[cfg(test)]
mod tests {
    use faraday_app_test::{TestView, seen};
    use faraday_kernel::route;

    use super::*;

    fn press(state: &mut State, press: Press) -> faraday_app_test::Seen<Msg, Out> {
        let view = TestView::device();
        seen(route::<Home>(state, Msg::Press(press), &view.ctx()))
    }

    /// Invariant: Each of Home's first actions does its own job and nothing else: three begin a flow, and Tips opens the guide.
    /// Regression: Restore or Spend from a backup is wired to Make a new wallet, so a person who asks for one starts another.
    /// Owner: app
    #[test]
    fn each_first_action_begins_its_own_flow() {
        let mut state = State::new();
        let out = press(&mut state, Press::Make).outs;
        assert!(matches!(out.as_slice(), [Out::CreateWallet]));
        let out = press(&mut state, Press::Restore).outs;
        assert!(matches!(out.as_slice(), [Out::RestoreWallet]));
        let out = press(&mut state, Press::SpendBackup).outs;
        assert!(matches!(out.as_slice(), [Out::SpendBackup]));
        let out = press(&mut state, Press::Tips).outs;
        assert!(matches!(out.as_slice(), [Out::Tips]));
    }
}
