use faraday_kernel::Never;
use faraday_kernel::{Carried, Ctx, Effects, Feature, View};

use crate::kept::{KEPT, Kept};
use crate::{BackupsList, Msg, Out, Press, State};

impl Feature for BackupsList {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    /// The records the previous process kept; none of the RAM-only parts.
    fn start(carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let mut state = State::new();
        if let Some(kept) = carried.take::<Kept>(KEPT) {
            state.area_mut().set_records(kept.records());
        }
        (state, Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(Press::Choose(at)) => {
                state.area_mut().set_at(at);
                state.area_mut().set_open(true);
                Effects::none()
            }
            Msg::Press(Press::Close) => {
                state.area_mut().set_open(false);
                Effects::none()
            }
            Msg::Press(Press::Session(_)) => Effects::none(),
            Msg::Press(Press::Make) => Effects::none().out(Out::CreateWallet),
            Msg::Press(Press::Restore) => Effects::none().out(Out::RestoreWallet),
            Msg::Press(Press::Open(wallet)) => Effects::none().out(Out::OpenWallet(wallet)),
            Msg::Press(Press::BackUp(wallet)) => {
                let shown = cx.view.session.wallet(wallet);
                let part_way = shown.is_some_and(|w| cx.view.facts.backups.part_way(w));
                Effects::none().out(Out::BackUp { wallet, part_way })
            }
            Msg::Press(Press::Place(wallet, at)) => {
                let id = cx
                    .view
                    .session
                    .wallet(wallet)
                    .map(|w| w.policy.id().to_hex());
                let kept = id
                    .and_then(|id| state.read(&id))
                    .is_some_and(|r| r.plan.is_some());
                // The wallet's chart, on its card, has the place an open vault's plan keeps.
                Effects::none().out(if kept {
                    Out::OpenWallet(wallet)
                } else {
                    Out::Place(wallet, at)
                })
            }
            Msg::Press(Press::Unlock(file, name)) => Effects::none().out(match file {
                Some(file) => Out::Unlock(file, name),
                None => Out::Vaults,
            }),
        }
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }

    fn carry(state: &mut State, into: &mut Carried) {
        into.put(KEPT, &Kept::of(state.area().records()));
    }
}
