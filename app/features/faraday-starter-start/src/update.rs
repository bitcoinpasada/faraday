use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};
use faraday_port::Text;
use faraday_port::system::{Bus, Disk, RestartFromStick};

use crate::hold::{Hold, Shared, holds};
use crate::reason::reason_text;
use crate::{Msg, Out, Press, StarterStart, State};

/// Why a press is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Something attached, or the way the screen is shared, holds the restart.
    Held,
    /// No Faraday stick is attached.
    NoStick,
    /// A virtual machine is never let through.
    VirtualMachine,
    /// A restart was asked and has not answered.
    Busy,
}

/// The Faraday stick attached by USB, if any.
pub(crate) fn stick<'a>(view: &'a View<'_>) -> Option<&'a Disk> {
    view.facts
        .system
        .disks
        .iter()
        .find(|d| d.bus == Bus::Usb && d.faraday.is_some())
}

/// The holds now.
pub(crate) fn held(state: &State, view: &View<'_>) -> Vec<Hold> {
    holds(
        &view.facts.system.concerns,
        &state.let_through,
        Shared {
            wireless_display: state.wireless_display,
            remote_session: state.remote_session,
        },
        state.anyway,
    )
}

impl Feature for StarterStart {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (
            State {
                let_through: Vec::new(),
                wireless_display: false,
                remote_session: false,
                anyway: false,
                restarting: false,
                failed: None,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(Press::Restart) => {
                let Some(disk) = stick(&cx.view) else {
                    return Effects::none();
                };
                state.restarting = true;
                state.failed = None;
                let device = disk.device.clone();
                Effects::none().ask(RestartFromStick { device }, (), |(), r| Msg::Restarted(r))
            }
            Msg::Press(Press::CheckAgain) => {
                state.anyway = false;
                Effects::none()
            }
            Msg::Press(Press::ContinueAnyway) => {
                let mut fx = Effects::none();
                for h in held(state, &cx.view) {
                    if let Some(id) = h.let_through() {
                        state.let_through.push(id.clone());
                        fx = fx.out(Out::LetThrough(id.clone()));
                    }
                }
                state.anyway = true;
                fx
            }
            Msg::Shared {
                wireless_display,
                remote_session,
            } => {
                // A share that begins again after Continue anyway holds again.
                if (wireless_display && !state.wireless_display)
                    || (remote_session && !state.remote_session)
                {
                    state.anyway = false;
                }
                state.wireless_display = wireless_display;
                state.remote_session = remote_session;
                Effects::none()
            }
            Msg::Restarted(r) => {
                state.restarting = false;
                match r {
                    Ok(()) => Effects::none(),
                    Err(reason) => {
                        state.failed = Some(Text::of(&reason_text(&reason)));
                        Effects::none().out(Out::RestartFailed)
                    }
                }
            }
        }
    }

    fn notice(_state: &mut State, _notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let Msg::Press(press) = msg else {
            return None;
        };
        let holds = held(state, view);
        match press {
            Press::Restart if state.restarting => Some(Refusal::Busy),
            Press::Restart if !holds.is_empty() => Some(Refusal::Held),
            Press::Restart if stick(view).is_none() => Some(Refusal::NoStick),
            Press::ContinueAnyway
                if holds.iter().any(|h| matches!(h, Hold::VirtualMachine(_))) =>
            {
                Some(Refusal::VirtualMachine)
            }
            Press::Restart | Press::CheckAgain | Press::ContinueAnyway => None,
        }
    }
}
