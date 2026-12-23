use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, FrameSheet, Holds, Notice, Public, View, Wiped,
};
use faraday_port::Text;
use faraday_port::ask::PrintJob;
use faraday_port::system::{
    BitLocker, BitLockerDo, BitLockerStep, CheckAgain, ConcernKind, ReadBitLocker, ReadRecoveryKey,
    Reason, RecoveryKey, RestartFromStick, RestartIntoFirmware,
};

use crate::bitlocker::KeyRead;
use crate::hold::Hold;
use crate::notes::{self, Notes};
use crate::phone;
use crate::state::stick;
use crate::words::{print_failed_text, reason_text};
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
    /// The elevation prompt is open, for a BitLocker step or the recovery key's read.
    Permission,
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

/// BitLocker's step, where the drive is as it needs it: one elevation prompt (§6.2).
fn step(state: &mut State, step: BitLockerStep, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !state.step_open(step, &cx.view) {
        return Effects::none();
    }
    state.stepping = true;
    state.step_failed = None;
    Effects::none().ask(BitLockerDo(step), (), |(), (done, now)| {
        Msg::BitLockerDone(done, now)
    })
}

/// Costs a picture drawn (`faraday_paper::pdf::notes`). Makes the sheet and has it opened to
/// print, with the recovery keys given on it (F49).
fn print(state: &mut State, keys: &[RecoveryKey], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let computer = cx.view.facts.system.computer.as_ref();
    let Some(notes) = computer.and_then(Notes::for_computer) else {
        return Effects::none();
    };
    let Some(pdf) = notes.pdf(cx.compute, keys) else {
        state.print_failed = Some(reason_text(&Reason::Adapter));
        return Effects::none();
    };
    state.print_failed = None;
    state.printing = true;
    let with_key = !keys.is_empty();
    Effects::none().ask(
        PrintJob {
            name: Text::of(notes::FILE_NAME),
            pdf,
            holds_secret: with_key,
        },
        with_key,
        Msg::Printed,
    )
}

/// BitLocker's state now is taken, and Home is told whether it is on.
fn drive_read(state: &mut State, read: Option<BitLocker>) -> Effects<Msg, Out> {
    state.drive_read(read);
    Effects::none().out(Out::BitLockerOn(state.protected()))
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
                print_failed: None,
                asking: None,
                drive: None,
                stepping: false,
                step_failed: None,
                include_key: false,
                key_read: KeyRead::No,
                key_printed: false,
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
            // With the recovery key on it, the sheet is made when the elevated copy has read it.
            Msg::Press(Press::Print) => {
                if state.include_key && state.bitlocker_offered(&cx.view).is_some() {
                    state.key_read = KeyRead::Wanted;
                    state.print_failed = None;
                    Effects::none().ask(ReadRecoveryKey, (), |(), r| Msg::RecoveryKey(r))
                } else {
                    print(state, &[], cx)
                }
            }
            Msg::Press(Press::IncludeKey) => {
                state.include_key = !state.include_key;
                Effects::none()
            }
            // The keys are dropped, and wiped, at the end of this step, printed or not.
            Msg::RecoveryKey(read) => {
                let wanted = state.key_read == KeyRead::Wanted && state.include_key;
                state.key_read = KeyRead::No;
                match read {
                    Ok(_) if !wanted => Effects::none(),
                    Ok(keys) if keys.is_empty() => {
                        state.print_failed = Some(reason_text(&Reason::NoRecoveryKey));
                        Effects::none()
                    }
                    Ok(keys) => print(state, &keys, cx),
                    Err(why) => {
                        state.print_failed = Some(reason_text(&why));
                        Effects::none()
                    }
                }
            }
            Msg::Printed(with_key, r) => {
                state.printing = false;
                state.key_printed |= with_key && r.is_ok();
                state.print_failed = r.err().map(|why| print_failed_text(&why, with_key));
                Effects::none()
            }
            Msg::Press(Press::Suspend) => step(state, BitLockerStep::Suspend, cx),
            Msg::Press(Press::Resume) => step(state, BitLockerStep::Resume, cx),
            Msg::BitLockerDone(done, now) => {
                state.stepping = false;
                state.step_failed = done.err().map(|why| reason_text(&why));
                drive_read(state, now)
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
            // A read that ends while a step is under way saw the drive as it was before: the step's
            // own answer says how it is.
            Msg::BitLocker(_) if state.stepping => Effects::none(),
            Msg::BitLocker(b) => drive_read(state, b),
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
            Press::Print if state.key_read != KeyRead::No => Some(Refusal::Permission),
            Press::Suspend | Press::Resume if state.stepping => Some(Refusal::Permission),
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
            | Press::IncludeKey
            | Press::Suspend
            | Press::Resume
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
    /// now holds the restart, so neither stands over what it no longer answers (§3.1a). The page
    /// left, the recovery key still being read for its sheet is dropped when it comes.
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Facts(FactsChanged::System) => {}
            Notice::Left => {
                if state.key_read == KeyRead::Wanted {
                    state.key_read = KeyRead::Dropped;
                }
                return Effects::none();
            }
            _ => return Effects::none(),
        }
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

#[cfg(test)]
mod tests {
    use faraday_app_test::{TestView, seen};
    use faraday_kernel::route;
    use faraday_organisms::content::Block;
    use faraday_port::Failure;
    use faraday_port::system::{Camera, Computer, Os, Protection};
    use faraday_text::secret::SecretText;

    use super::*;

    /// Invariant: Continue anyway lets through what is shared when it is pressed, not a share that begins afterwards, and checking the computer again takes it back.
    /// Regression: Continue anyway stands for the rest of the run, so a screen shared later, or checked again, no longer holds the restart.
    /// Owner: app
    #[test]
    fn a_share_that_begins_after_continue_anyway_holds_the_restart_again() {
        let view = TestView::demo();
        let cx = view.ctx();
        let mut state = StarterStart::start(&mut Carried::empty(), &cx).0;
        let mut send = |msg| {
            let _ = route::<StarterStart>(&mut state, msg, &cx);
            let restart = Msg::Press(Press::RestartFirmware);
            matches!(
                StarterStart::refuses(&state, &restart, &cx.view),
                Some(Refusal::Held)
            )
        };
        let shared = |wireless_display, remote_session| Msg::Shared {
            wireless_display,
            remote_session,
        };
        assert!(send(shared(true, false)));
        assert!(!send(Msg::Press(Press::ContinueAnyway)));
        assert!(send(shared(true, true)), "a remote session began");
        assert!(!send(Msg::Press(Press::ContinueAnyway)));
        assert!(send(Msg::Press(Press::CheckAgain)));
    }

    /// A test view of a Windows computer.
    fn windows() -> TestView {
        TestView::demo().with_computer(Computer {
            os: Os::Windows,
            maker: Text::new(),
            model: Text::new(),
            family: Text::new(),
            uefi: true,
            arm: false,
            secure_boot: Some(true),
            tpm_unlock: false,
            camera: Camera::Unknown,
        })
    }

    /// BitLocker's read of the system drive.
    fn drive(protection: Protection) -> Option<BitLocker> {
        Some(BitLocker {
            drive: Text::of("C:"),
            protection,
            starts_left: None,
        })
    }

    /// Whether the Restart sheet, asked for the stick, restarts by a hold.
    fn held_back(state: &State, view: &View<'_>) -> bool {
        let Some(model) = crate::sheet(state, view) else {
            panic!("no Restart sheet");
        };
        let body = &model.dialog.sheet.body.0;
        body.iter().any(|b| matches!(b, Block::Hold(_)))
    }

    /// Invariant: With BitLocker on, the Restart sheet keeps its hold until a sheet that carries the recovery key has been opened to print.
    /// Regression: A print that failed, or a sheet without the key, lifts the hold on the restart, and Windows then asks for a key the person does not have.
    /// Owner: app
    #[test]
    fn only_an_opened_sheet_with_the_key_counts_as_the_key_printed() {
        let view = windows();
        let cx = view.ctx();
        let mut state = StarterStart::start(&mut Carried::empty(), &cx).0;
        let _ = route::<StarterStart>(&mut state, Msg::BitLocker(drive(Protection::On)), &cx);
        let mut after = |msg| {
            let _ = route::<StarterStart>(&mut state, msg, &cx);
            held_back(&state, &cx.view)
        };
        assert!(after(Msg::Ask(RestartTo::Stick)));
        assert!(after(Msg::Printed(true, Err(Failure::Gone))));
        assert!(after(Msg::Printed(false, Ok(Text::of("sheet.pdf")))));
        assert!(!after(Msg::Printed(true, Ok(Text::of("sheet.pdf")))));
    }

    /// Invariant: A recovery key that arrives after "include the key" was turned off is dropped: nothing is printed.
    /// Regression: The key asked for is printed although the person has since turned it off.
    /// Owner: app
    #[test]
    fn a_key_read_after_it_was_turned_off_is_not_printed() {
        let view = windows();
        let cx = view.ctx();
        let mut state = StarterStart::start(&mut Carried::empty(), &cx).0;
        let mut asked = |msg| seen(route::<StarterStart>(&mut state, msg, &cx)).asks.len();
        asked(Msg::BitLocker(drive(Protection::On)));
        asked(Msg::Press(Press::IncludeKey));
        assert_eq!(asked(Msg::Press(Press::Print)), 1, "the key is read");
        asked(Msg::Press(Press::IncludeKey));
        let key = RecoveryKey {
            drive: Text::of("C:"),
            id: Text::of("ID"),
            key: SecretText::of("111111-222222-333333-444444-555555-666666-777777-888888"),
        };
        assert_eq!(asked(Msg::RecoveryKey(Ok(vec![key]))), 0);
    }

    /// Invariant: A read of BitLocker that ends while a step is under way is not taken: the step's own answer says how the drive is.
    /// Regression: A read made before the step overwrites what is known with how the drive was, and the restart's hold follows it.
    /// Owner: app
    #[test]
    fn a_bitlocker_read_is_not_taken_while_a_step_runs() {
        let view = windows();
        let cx = view.ctx();
        let mut state = StarterStart::start(&mut Carried::empty(), &cx).0;
        let mut send = |msg| seen(route::<StarterStart>(&mut state, msg, &cx));
        send(Msg::BitLocker(drive(Protection::On)));
        assert_eq!(send(Msg::Press(Press::Suspend)).asks.len(), 1);
        assert!(
            send(Msg::BitLocker(drive(Protection::None)))
                .outs
                .is_empty()
        );
    }
}
