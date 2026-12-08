use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};
use faraday_port::system::{Protection, ReadBitLocker};

use crate::checks::{Card, Facts};
use crate::{Item, Msg, Out, Press, RestartTo, StarterHome, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Something holds the restart (§3.1a): the item named on the card goes first.
    Held,
    /// Another encryption product's rescue disk or password is not yet confirmed (§6.4).
    RescueFirst,
}

/// The facts Home's lookups read: the system's, with what Home keeps.
pub(crate) fn facts<'a>(state: &'a State, view: &'a View<'_>) -> Option<Facts<'a>> {
    let system = &view.facts.system;
    let computer = system.computer.as_ref()?;
    Some(Facts {
        computer,
        disks: &system.disks,
        concerns: &system.concerns,
        let_through: &state.let_through,
        bitlocker_on: state.bitlocker_on,
        other_open: system.other_encryption.is_some() && !state.rescue_confirmed,
        stick_restart_failed: state.stick_restart_failed,
    })
}

impl Feature for StarterHome {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    /// BitLocker is read once at the start; Linux's adapter answers none.
    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (
            State::new(),
            Effects::none().ask(ReadBitLocker, (), |(), b| Msg::BitLocker(b)),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::BitLocker(b) => {
                state.bitlocker_on = b.is_some_and(|b| b.protection == Protection::On);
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
            Msg::Press(Press::Card) => {
                match facts(state, &cx.view).map(|f| f.card()) {
                    Some(Card::Make) | None => Effects::none().out(Out::Make),
                    Some(Card::Rescue) => {
                        state.rescue_confirmed = true;
                        Effects::none()
                    }
                    Some(Card::Firmware) => Effects::none().out(Out::Restart(RestartTo::Firmware)),
                    Some(Card::Stick) => Effects::none().out(Out::Restart(RestartTo::Stick)),
                }
            }
            Msg::Press(Press::Rescue) => {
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
        }
    }

    /// Home holds no secret and reads its facts live: every notice leaves it as it is.
    fn notice(_state: &mut State, _notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        Effects::none()
    }

    /// The card's restart waits while something holds it or the rescue is not confirmed; a
    /// computer not read yet offers Make a Faraday stick alone.
    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let Msg::Press(Press::Card) = msg else {
            return None;
        };
        let f = facts(state, view)?;
        match f.card() {
            Card::Make | Card::Rescue => None,
            Card::Firmware | Card::Stick if !f.restart_holds().is_empty() => Some(Refusal::Held),
            Card::Firmware | Card::Stick if f.other_open => Some(Refusal::RescueFirst),
            Card::Firmware | Card::Stick => None,
        }
    }
}
