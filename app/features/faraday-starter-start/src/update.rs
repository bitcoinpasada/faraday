use faraday_kernel::{Carried, Ctx, Effects, Feature, FrameSheet, Public, View};
use faraday_port::system::{RestartFromStick, RestartIntoFirmware};

use crate::hold::Hold;
use crate::state::stick;
use crate::words::reason_text;
use crate::{Msg, Out, Press, RestartTo, StarterStart, State};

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
                sheet: None,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            // The page's restart is the stick's, asked once on the sheet.
            Msg::Press(Press::Restart) => Self::update(state, Msg::Ask(RestartTo::Stick), cx),
            Msg::Ask(to) => {
                state.sheet = Some(to);
                Effects::none().out(Out::Front(Some(FrameSheet::Restart)))
            }
            Msg::Press(Press::CancelRestart) => {
                state.sheet = None;
                Effects::none().out(Out::Front(None))
            }
            Msg::Press(Press::RestartNow) => {
                let Some(to) = state.sheet.take() else {
                    return Effects::none();
                };
                let gone = Effects::none().out(Out::Front(None));
                state.failed = None;
                match to {
                    RestartTo::Stick => {
                        let Some(disk) = stick(&cx.view) else {
                            return gone;
                        };
                        state.restarting = true;
                        let device = disk.device.clone();
                        gone.ask(RestartFromStick { device }, to, |to, r| {
                            Msg::Restarted(to, r)
                        })
                    }
                    RestartTo::Firmware => {
                        state.restarting = true;
                        gone.ask(RestartIntoFirmware, to, |to, r| Msg::Restarted(to, r))
                    }
                }
            }
            Msg::Press(Press::CheckAgain) => {
                state.anyway = false;
                Effects::none()
            }
            Msg::Press(Press::ContinueAnyway) => {
                let mut fx = Effects::none();
                for h in state.held(&cx.view) {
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
            Msg::Restarted(to, r) => {
                state.restarting = false;
                match r {
                    Ok(()) => Effects::none(),
                    Err(reason) => {
                        state.failed = Some(reason_text(&reason));
                        // Home offers the firmware's restart where the stick's did not happen.
                        if to == RestartTo::Stick {
                            Effects::none().out(Out::RestartFailed)
                        } else {
                            Effects::none()
                        }
                    }
                }
            }
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let Msg::Press(press) = msg else {
            return None;
        };
        let holds = state.held(view);
        match press {
            Press::Restart | Press::RestartNow if state.restarting => Some(Refusal::Busy),
            Press::Restart | Press::RestartNow if !holds.is_empty() => Some(Refusal::Held),
            Press::Restart if stick(view).is_none() => Some(Refusal::NoStick),
            Press::RestartNow if state.sheet == Some(RestartTo::Stick) && stick(view).is_none() => {
                Some(Refusal::NoStick)
            }
            Press::ContinueAnyway if holds.iter().any(|h| matches!(h, Hold::VirtualMachine(_))) => {
                Some(Refusal::VirtualMachine)
            }
            Press::Restart
            | Press::RestartNow
            | Press::CancelRestart
            | Press::CheckAgain
            | Press::ContinueAnyway => None,
        }
    }
}
