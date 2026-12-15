use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, FrameSheet, Holds, Notice, Public, View, Wiped,
};
use faraday_port::Text;
use faraday_port::ask::PrintJob;
use faraday_port::bytes::Bytes;
use faraday_port::system::{
    CheckAgain, ConcernKind, ReadBitLocker, RestartFromStick, RestartIntoFirmware,
};

use crate::hold::Hold;
use crate::notes::{self, Notes};
use crate::phone;
use crate::state::{Drive, stick};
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
    /// The notes sheet was sent to print and has not answered.
    Printing,
}

/// The item of concern a Let through sheet can ask about: attached, not a virtual machine and not
/// let through already (§3.1a).
fn askable(state: &State, id: &Text, view: &View<'_>) -> bool {
    !state.let_through.contains(id)
        && view
            .facts
            .system
            .concerns
            .iter()
            .any(|c| &c.id == id && c.kind != ConcernKind::VirtualMachine)
}

/// BitLocker is read again.
fn read_bitlocker(fx: Effects<Msg, Out>) -> Effects<Msg, Out> {
    fx.ask(ReadBitLocker, (), |(), b| Msg::BitLocker(b))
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
                rescue_confirmed: false,
                printing: false,
                print_failed: false,
                asking: None,
                bitlocker: None,
                phone: Wiped::new(None, |_| Holds::NONE, |q| *q = None),
            },
            read_bitlocker(Effects::none()),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            // The page's restart is the stick's, asked once on the sheet.
            Msg::Press(Press::Restart) => Self::update(state, Msg::Ask(RestartTo::Stick), cx),
            Msg::Press(Press::RestartFirmware) => {
                Self::update(state, Msg::Ask(RestartTo::Firmware), cx)
            }
            Msg::Press(Press::Rescue) => {
                state.rescue_confirmed = true;
                Effects::none().out(Out::Rescued)
            }
            Msg::Rescued => {
                state.rescue_confirmed = true;
                Effects::none()
            }
            // Costs a picture drawn (`faraday_paper::pdf::notes`); the sheet holds nothing secret.
            Msg::Press(Press::Print) => {
                let Some(notes) = cx
                    .view
                    .facts
                    .system
                    .computer
                    .as_ref()
                    .and_then(Notes::for_computer)
                else {
                    return Effects::none();
                };
                state.print_failed = false;
                state.printing = true;
                let pdf = notes.pdf(cx.compute);
                Effects::none().ask(
                    PrintJob {
                        name: Text::of(notes::FILE_NAME),
                        pdf: Bytes::new(pdf),
                        holds_secret: false,
                    },
                    (),
                    |(), r| Msg::Printed(r),
                )
            }
            Msg::Printed(r) => {
                state.printing = false;
                state.print_failed = r.is_err();
                Effects::none()
            }
            Msg::Ask(to) => {
                state.sheet = Some(to);
                if state.phone.is_none() {
                    *state.phone = phone::code(cx);
                }
                let fx = Effects::none().out(Out::Front(Some(FrameSheet::Restart)));
                // A sheet that opens with BitLocker unread reads it again (§6.2).
                if state.bitlocker_unread(&cx.view) {
                    read_bitlocker(fx)
                } else {
                    fx
                }
            }
            Msg::Press(Press::CancelRestart) => {
                state.sheet = None;
                Effects::none().out(Out::TakeOut(FrameSheet::Restart))
            }
            Msg::Opened => {
                if state.phone.is_none() {
                    *state.phone = phone::code(cx);
                }
                read_bitlocker(Effects::none())
            }
            Msg::BitLocker(b) => {
                state.bitlocker = Drive::of(b.as_ref());
                let on = state.bitlocker == Some(Drive::On);
                Effects::none().out(Out::BitLockerOn(on))
            }
            Msg::AskLetThrough(id) | Msg::Press(Press::LetThroughAsk(id)) => {
                if askable(state, &id, &cx.view) {
                    state.asking = Some(id);
                    Effects::none().out(Out::Front(Some(FrameSheet::LetThrough)))
                } else {
                    Effects::none()
                }
            }
            Msg::Press(Press::LetThrough) => {
                let fx = Effects::none().out(Out::TakeOut(FrameSheet::LetThrough));
                match state.asking.take() {
                    Some(id) if !state.let_through.contains(&id) => {
                        state.let_through.push(id.clone());
                        fx.out(Out::LetThrough(id))
                    }
                    _ => fx,
                }
            }
            Msg::Press(Press::CancelLetThrough) => {
                state.asking = None;
                Effects::none().out(Out::TakeOut(FrameSheet::LetThrough))
            }
            Msg::Press(Press::Guide(id)) => Effects::none().out(Out::Guide(id)),
            Msg::Press(Press::RestartNow) => {
                let Some(to) = state.sheet.take() else {
                    return Effects::none();
                };
                let gone = Effects::none().out(Out::TakeOut(FrameSheet::Restart));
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
                        gone.ask(RestartIntoFirmware, to, Msg::Restarted)
                    }
                }
            }
            // The computer is checked again, and what Continue anyway let through holds again.
            Msg::Press(Press::CheckAgain) => {
                state.anyway = false;
                Effects::none().ask(CheckAgain, (), |(), ()| Msg::CheckedAgain)
            }
            Msg::CheckedAgain => Effects::none(),
            // Only a wireless display and a remote session are let through at once: a TV or a KVM
            // switch asks on its own sheet, by its id.
            Msg::Press(Press::ContinueAnyway) => {
                state.anyway = true;
                Effects::none()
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

    /// A TV or a KVM switch's Continue anyway is the Let through sheet's, asked once per item;
    /// a virtual machine is never let through. With BitLocker on or not read, the Restart sheet
    /// takes no Restart button but a hold that sends the same press (F136): no refusal here.
    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let Msg::Press(press) = msg else {
            return None;
        };
        let holds = state.held(view);
        match press {
            Press::Restart | Press::RestartFirmware | Press::RestartNow if state.restarting => {
                Some(Refusal::Busy)
            }
            Press::Restart | Press::RestartFirmware | Press::RestartNow if !holds.is_empty() => {
                Some(Refusal::Held)
            }
            Press::Print if state.printing => Some(Refusal::Printing),
            Press::Restart if stick(view).is_none() => Some(Refusal::NoStick),
            Press::RestartNow if state.sheet == Some(RestartTo::Stick) && stick(view).is_none() => {
                Some(Refusal::NoStick)
            }
            Press::ContinueAnyway if holds.iter().any(|h| matches!(h, Hold::VirtualMachine(_))) => {
                Some(Refusal::VirtualMachine)
            }
            Press::LetThroughAsk(id) if is_vm(id, view) => Some(Refusal::VirtualMachine),
            Press::Restart
            | Press::RestartFirmware
            | Press::Print
            | Press::Rescue
            | Press::RestartNow
            | Press::CancelRestart
            | Press::CheckAgain
            | Press::ContinueAnyway
            | Press::LetThroughAsk(_)
            | Press::LetThrough
            | Press::CancelLetThrough
            | Press::Guide(_) => None,
        }
    }

    /// The Let through sheet goes when its item is gone, and the Restart sheet when something
    /// now holds the restart, so neither stands over what it no longer answers (§3.1a).
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let Notice::Facts(FactsChanged::System) = notice else {
            return Effects::none();
        };
        let mut fx = Effects::none();
        if let Some(id) = &state.asking
            && !askable(state, id, &cx.view)
        {
            state.asking = None;
            fx = fx.out(Out::TakeOut(FrameSheet::LetThrough));
        }
        if state.sheet.is_some() && !state.held(&cx.view).is_empty() {
            state.sheet = None;
            fx = fx.out(Out::TakeOut(FrameSheet::Restart));
        }
        fx
    }
}

/// Whether the item of concern with this id is a virtual machine.
fn is_vm(id: &Text, view: &View<'_>) -> bool {
    view.facts
        .system
        .concerns
        .iter()
        .any(|c| &c.id == id && c.kind == ConcernKind::VirtualMachine)
}
