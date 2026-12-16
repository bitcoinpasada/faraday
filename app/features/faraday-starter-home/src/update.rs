use faraday_kernel::{Carried, Ctx, Effects, Feature, Public, View};
use faraday_port::system::CheckAgain;

use crate::checks::Card;
use crate::{Item, Msg, Out, Press, RestartTo, StarterHome, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Something holds the restart (§3.1a): the item named on the card goes first.
    Held,
    /// Another encryption product's rescue disk or password is not yet confirmed (§6.4).
    RescueFirst,
}

impl Feature for StarterHome {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    /// BitLocker is read by the Start feature, which tells the composite; Home is given it.
    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::BitLockerOn(on) => {
                state.bitlocker_on = on;
                Effects::none()
            }
            Msg::CheckedAgain => Effects::none(),
            Msg::Boot(line) => {
                state.boot = line;
                Effects::none()
            }
            Msg::LetThrough(id) => {
                if !state.let_through.contains(&id) {
                    state.let_through.push(id);
                }
                Effects::none()
            }
            Msg::StickRestartFailed => {
                state.stick_restart_failed = true;
                Effects::none()
            }
            Msg::Press(Press::Card) => match state.facts(&cx.view).map(|f| f.card()) {
                Some(Card::Make) | None => Effects::none().out(Out::Make),
                Some(Card::Rescue) => {
                    state.rescue_confirmed = true;
                    Effects::none().out(Out::Rescued)
                }
                Some(Card::Firmware) => Effects::none().out(Out::Restart(RestartTo::Firmware)),
                Some(Card::Stick) => Effects::none().out(Out::Restart(RestartTo::Stick)),
            },
            Msg::Press(Press::Rescue) => {
                state.rescue_confirmed = true;
                Effects::none().out(Out::Rescued)
            }
            Msg::Rescued => {
                state.rescue_confirmed = true;
                Effects::none()
            }
            Msg::Press(Press::Item(Item::MakeStick)) => Effects::none().out(Out::Make),
            Msg::Press(Press::Item(Item::Start)) => Effects::none().out(Out::Start),
            Msg::Press(Press::Item(Item::SecureBootOn)) => Effects::none().out(Out::SecureBootBack),
            Msg::Press(Press::Appearance) => Effects::none().out(Out::Appearance),
            Msg::Press(Press::About) => Effects::none().out(Out::About),
            Msg::Press(Press::Update) => Effects::none().out(Out::Update),
            Msg::Press(Press::RemoveEntry) => Effects::none().out(Out::RemoveEntry),
            Msg::Press(Press::Demo) => Effects::none().out(Out::Demo),
            Msg::Press(Press::ContinueAnyway(id)) => Effects::none().out(Out::LetThroughAsk(id)),
            Msg::Press(Press::CheckAgain) => {
                Effects::none().ask(CheckAgain, (), |(), ()| Msg::CheckedAgain)
            }
            Msg::Press(Press::Guide(id)) => Effects::none().out(Out::Guide(id)),
        }
    }

    /// The card's restart waits while something holds it or the rescue is not confirmed; a
    /// computer not read yet offers Make a Faraday stick alone.
    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let Msg::Press(Press::Card) = msg else {
            return None;
        };
        let f = state.facts(view)?;
        match f.card() {
            Card::Make | Card::Rescue => None,
            Card::Firmware | Card::Stick if !f.restart_holds().is_empty() => Some(Refusal::Held),
            Card::Firmware | Card::Stick if f.other_open => Some(Refusal::RescueFirst),
            Card::Firmware | Card::Stick => None,
        }
    }
}
