use faraday_kernel::session::Draw;
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, FrameSheet, Gate, Notice, Public, Started, View,
};
use faraday_port::Order;
use faraday_port::devices::InputId;

use crate::check::DeviceCheck;
use crate::inputs::{Admitted, DRAW_LEN, DRAW_WHAT, Hit, Inputs, Tried};
use crate::{BOOT_LIST_MS, COUNTS, Devices, Msg, Out, Press, Said, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// Continue anyway, with a virtual machine held: there is no way on.
    VirtualMachine,
    /// Let through before the sheet asked.
    NotAsked,
    /// I understand, while something is still held.
    StillHeld,
}

type Fx = Effects<Msg, Out>;

/// Asks for the randomness of device `id`'s code and targets, once.
fn draw(state: &mut State, id: u32) -> Fx {
    if state.is_asked(id) || !state.inputs().needs_code(id) {
        return Effects::none();
    }
    state.ask(id, true);
    Effects::none().change(
        Draw {
            what: DRAW_WHAT,
            n: DRAW_LEN,
        },
        id,
        |id, bytes| Msg::Drawn { id, bytes },
    )
}

/// What the adapter has not been told of the devices decided.
fn decided(state: &mut State) -> Fx {
    state
        .inputs_mut()
        .decisions()
        .into_iter()
        .fold(Effects::none(), |fx, (id, believed)| {
            fx.order(Order::DecideInput {
                id: InputId(id),
                believed,
            })
        })
}

/// The New input sheet shows while a device has acted and waits, and goes when none has; the
/// adapter's arrow aims at a pointer whose targets show.
fn input_sheet(state: &mut State) -> Fx {
    let (shown, aims) = match state.inputs().shown() {
        Some(d) => (
            true,
            (d.pointer && !d.touch && state.inputs().by_target(d)).then_some(d.id),
        ),
        None => (false, None),
    };
    let id = state.inputs().shown().map(|d| d.id);
    state.sheet_shows(id);
    let mut fx = Effects::none();
    if shown && !state.input_up() {
        state.set_input_up(true);
        fx = fx.out(Out::Front(Some(FrameSheet::NewInput)));
    } else if !shown && state.input_up() {
        state.set_input_up(false);
        state.set_target_drawn(false);
        fx = fx.out(Out::Away(FrameSheet::NewInput));
    }
    if aims != state.aimed() {
        state.aim(aims);
        fx = fx.order(Order::AimInput(aims.map(InputId)));
    }
    fx
}

/// The Devices sheet comes up when an item is held and it is due.
fn devices_sheet(state: &mut State) -> Fx {
    if state.check_mut().take_due() && !state.devices_up() {
        state.set_devices_up(true);
        Effects::none().out(Out::Front(Some(FrameSheet::Devices)))
    } else {
        Effects::none()
    }
}

/// The sheet is up and what it stood for has ended (a look that worked took the items away, a
/// stick's arrival the press) with nothing waiting: it has no button to go by, so it goes.
fn emptied(state: &mut State) -> Fx {
    if state.devices_up() && state.check().held().is_empty() && state.waiting().is_none() {
        state.set_devices_up(false);
        Effects::none().out(Out::Away(FrameSheet::Devices))
    } else {
        Effects::none()
    }
}

/// What a check's change led to: secrets on show go off the screen, and the sheet comes.
fn arrived(state: &mut State, arrived: bool) -> Fx {
    let fx = if arrived {
        Effects::none().out(Out::Hide)
    } else {
        Effects::none()
    };
    fx.and(devices_sheet(state))
}

/// The hold ended: the sheet goes, and what waited carries on. With a stick in, what waited is
/// dropped unanswered, as a new ask is: no reveal opens (SECURITY-MODEL, "A stick plugged in
/// while a vault is open").
fn released(state: &mut State, stick_in: bool) -> Fx {
    let mut fx = Effects::none();
    if state.devices_up() {
        state.set_devices_up(false);
        fx = fx.out(Out::Away(FrameSheet::Devices));
    }
    match state.waiting() {
        Some(_) if stick_in => {
            state.wait(None);
            fx
        }
        Some(gate) => {
            state.wait(None);
            fx.out(cleared(state, gate))
        }
        None => fx,
    }
}

/// The waiting press goes through the hold again once nothing is named (`main`'s
/// `device_released`): while a reminder is still due it stays held under the sheet, which then
/// shows the reminders and I understand.
fn rerun(state: &mut State, stick_in: bool) -> Fx {
    match state.waiting() {
        Some(_) if state.check().holding() => Effects::none(),
        _ => released(state, stick_in),
    }
}

/// The press that would show a secret may go on: a code let through is remembered, so that the
/// next reveal takes it off the screen (F349).
fn cleared(state: &mut State, gate: Gate) -> Out {
    if gate.is_code() {
        state.set_code_up(true);
    }
    Out::Cleared(gate)
}

/// A press that would show a secret.
fn reveal(state: &mut State, gate: Gate) -> Fx {
    if !state.check().holding() {
        return Effects::none().out(cleared(state, gate));
    }
    // A second press replaces the first.
    state.wait(Some(gate));
    state.check_mut().set_asking(false);
    if state.devices_up() {
        Effects::none()
    } else {
        state.set_devices_up(true);
        Effects::none().out(Out::Front(Some(FrameSheet::Devices)))
    }
}

fn press(state: &mut State, press: Press, stick_in: bool) -> Fx {
    match press {
        Press::Check => {
            if state.check_mut().check_again() {
                Effects::none().note(Said::Still)
            } else {
                rerun(state, stick_in)
            }
        }
        Press::Continue => {
            if !state.check().refuses() {
                state.check_mut().set_asking(true);
            }
            Effects::none()
        }
        Press::LetThrough => {
            if !state.check_mut().let_all_through() {
                return Effects::none();
            }
            // What the sheet listed with them is seen too.
            if state.waiting().is_some() {
                state.check_mut().understand();
            }
            released(state, stick_in)
        }
        Press::Understood => {
            if !state.check().held().is_empty() {
                return Effects::none();
            }
            state.check_mut().understand();
            released(state, stick_in)
        }
        Press::Cancel => {
            // What was pressed while held is not done, and Continue anyway asks again.
            state.wait(None);
            state.check_mut().set_asking(false);
            if state.devices_up() {
                state.set_devices_up(false);
                Effects::none().out(Out::Away(FrameSheet::Devices))
            } else {
                Effects::none()
            }
        }
        Press::PowerOff => Effects::none().out(Out::PowerOff),
        Press::Ignore(id) => {
            state.inputs_mut().ignore(id);
            decided(state).and(input_sheet(state))
        }
        Press::Use(id) => believe(state, id),
        Press::CloseNotice => {
            state.inputs_mut().notice_close();
            Effects::none()
        }
        // The mark of a wireless receiver tells its reminder again, as a toast.
        Press::ReceiverMark => Effects::none().note(Said::Receiver),
        Press::CloseBootList => {
            state.set_boot(None);
            Effects::none()
        }
        // Only a trusted pointer's or touch's press reaches here: a held device's is the root's
        // `Msg::Hit`, and the target has no place in the Tab order, so no key presses it (the
        // keyboard's way in is `enter_key`, after a quiet keyboard). It lets the device whose
        // target it pressed in at once (F202).
        Press::Target { id, .. } => {
            let inputs = state.inputs();
            if inputs
                .shown()
                .is_some_and(|d| d.id == id && inputs.by_target(d))
            {
                believe(state, id)
            } else {
                Effects::none()
            }
        }
        Press::Aimed(drawn) => {
            state.set_target_drawn(drawn);
            Effects::none()
        }
    }
}

/// The device is believed from now on, and the toast says what kind.
fn believe(state: &mut State, id: u32) -> Fx {
    let Some(d) = state.inputs_mut().believe(id) else {
        return Effects::none();
    };
    let said = match (d.keyboard, d.pointer, d.touch) {
        (_, _, true) => Said::TouchIn(d.name.clone()),
        (true, true, _) => Said::KeyboardPointerIn(d.name.clone()),
        (true, false, _) => Said::KeyboardIn(d.name.clone()),
        _ => Said::PointerIn(d.name.clone()),
    };
    decided(state).note(said).and(input_sheet(state))
}

/// What a held-back device's try led to.
fn tried(state: &mut State, tried: Tried, touch_wrong: bool, id: u32) -> Fx {
    match tried {
        Tried::Nothing => Effects::none(),
        Tried::Matched => believe(state, id),
        Tried::KeptOut { name, touch, limit } => {
            let said = if limit {
                Said::Ignoring {
                    alone: state.inputs().alone(),
                }
            } else if touch_wrong {
                if touch {
                    Said::WrongTaps(name.clone())
                } else {
                    Said::WrongPresses(name.clone())
                }
            } else {
                Said::WrongCode(name.clone())
            };
            decided(state).note(said).and(input_sheet(state))
        }
    }
}

/// The device acted: it asks for its sheet.
fn used(state: &mut State, id: u32) -> Fx {
    if state.inputs_mut().used(id) {
        input_sheet(state)
    } else {
        Effects::none()
    }
}

impl Feature for Devices {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Fx) {
        let read = cx.view.facts.abilities.holds_back_input;
        let mut inputs = Inputs::default();
        if let Some(counts) = carried.take(COUNTS) {
            inputs.set_carry(counts);
        }
        let check = DeviceCheck::machine(read, &cx.view.facts.machine);
        let mut state = State::new(check, inputs);
        let mut fx = Effects::none();
        if read {
            fx = fx.order(Order::WatchDevices(true));
        }
        // What the machine says of itself is held from the start.
        let held = state.check_mut().refresh();
        state_with(state, held, fx)
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Fx {
        let fx = step(state, msg, cx);
        // The frame after this update draws what it left: the Enter line's wait starts with it.
        state.enter_drawn(cx.view.clock.now_ms);
        fx
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match notice {
            Notice::Facts(FactsChanged::Time)
                if state
                    .boot_since()
                    .is_some_and(|since| cx.view.clock.now_ms >= since + BOOT_LIST_MS) =>
            {
                state.set_boot(None);
                // The boot list goes from the screen.
                Effects::none().shown()
            }
            // A stick arrived: what waited for the check is dropped unanswered, so no reveal
            // opens on it (SECURITY-MODEL, "A stick plugged in while a vault is open"). No ask is
            // taken while one is in (`step`), so at a stick's pull there is none to drop. A sheet
            // that stood for the dropped press alone goes with it.
            Notice::Facts(FactsChanged::Sticks) => {
                state.wait(None);
                emptied(state)
            }
            // The Devices sheet is not on show any more (Back, a lock's sheet over it): what
            // waited for the check is dropped, and Continue anyway asks again. The New input
            // sheet stays until its device is decided (F202), so this does not touch it.
            Notice::Left => {
                state.set_code_up(false);
                state.wait(None);
                state.check_mut().set_asking(false);
                state.set_devices_up(false);
                Effects::none()
            }
            _ => Effects::none(),
        }
    }

    fn refuses(state: &State, msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        let check = state.check();
        match msg {
            Msg::Press(Press::Continue) if check.refuses() => Some(Refusal::VirtualMachine),
            Msg::Press(Press::LetThrough) if check.refuses() => Some(Refusal::VirtualMachine),
            Msg::Press(Press::LetThrough) if !check.asking() => Some(Refusal::NotAsked),
            Msg::Press(Press::Understood) if !check.held().is_empty() => Some(Refusal::StillHeld),
            _ => None,
        }
    }

    /// The counts of the door: devices kept out, presses beside a target, wrong letters.
    fn carry(state: &mut State, into: &mut Carried) {
        into.put(COUNTS, &state.inputs().carry());
    }
}

/// The state at start with the Devices sheet due when something is held.
fn state_with(mut state: State, _held: bool, fx: Fx) -> (State, Fx) {
    let more = devices_sheet(&mut state);
    (state, fx.and(more))
}

/// What a message does; `update` then starts or ends the Enter line's wait.
fn step(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Fx {
    let stick_in = cx.view.facts.stick_in();
    match msg {
        Msg::Press(p) => press(state, p, stick_in),
        // With a stick in no secret is shown (SECURITY-MODEL, "A stick plugged in while a vault
        // is open"): the ask goes unanswered, so the reveal that asked stays shut. Every reveal
        // of the app and of the vault owners asks here.
        Msg::Reveal(_) | Msg::Code(_) if stick_in => Effects::none(),
        // A code on the screen is the only secret on it (F349): a code coming on takes every
        // other secret off first, and a secret shown while a code is up takes the code off. The
        // hide goes to every feature, and the ask after it, which the hide keeps.
        Msg::Reveal(gate) if gate.is_code() || state.code_up() => {
            state.set_code_up(false);
            Effects::none().out(Out::Hide).then(Msg::Code(gate))
        }
        Msg::Reveal(gate) | Msg::Code(gate) => reveal(state, gate),
        Msg::Usb(devices) => {
            let a = state.check_mut().usb(&devices);
            arrived(state, a).and(emptied(state))
        }
        Msg::Screen(edid) => {
            let a = state.check_mut().screen_changed(edid.as_ref());
            arrived(state, a).and(emptied(state))
        }
        Msg::Unread(source) => {
            let a = state.check_mut().unread(source);
            arrived(state, a)
        }
        // Shown once per power-on: the adapter tells it again at every reset, and a lock or
        // a move shows nothing.
        Msg::BootUsb(names) => {
            if !names.is_empty() && state.boot().is_none() && cx.view.started == Started::Power {
                state.set_boot(Some((names, cx.view.clock.now_ms)));
            }
            Effects::none()
        }
        Msg::NewInput {
            id,
            name,
            keyboard,
            pointer,
            touch,
        } => {
            let kinds = (keyboard, pointer, touch);
            let shown = name.clone();
            match state.inputs_mut().admit(id, name, kinds) {
                Admitted::Known => Effects::none(),
                Admitted::Ignored => decided(state).note(Said::Ignoring {
                    alone: state.inputs().alone(),
                }),
                Admitted::Held => {
                    let fx = draw(state, id);
                    // A notice only: the sheet comes when the device is used.
                    if keyboard {
                        fx
                    } else {
                        fx.note(Said::NewDeviceHeld(shown))
                    }
                }
            }
        }
        Msg::Typed { id, ch } => {
            // A key typed on a keyboard takes the notice away; the keyboards stay held.
            if state.inputs().is_held(id) {
                state.inputs_mut().notice_close();
            }
            let fx = used(state, id).and(draw(state, id));
            let t = state.inputs_mut().typed(id, ch);
            fx.and(tried(state, t, false, id))
        }
        Msg::Tapped { id } => {
            // A device's first touch or press only brings up its sheet: it could not aim at
            // what was not drawn. Where later ones landed is the root's (`Msg::Hit`).
            used(state, id).and(draw(state, id))
        }
        Msg::Hit { id, hit } => {
            // A device not yet used is only marked used, as its first press is: it could not
            // aim at a sheet it had not brought up, so nothing counts.
            if !state.inputs().is_used(id) {
                return used(state, id).and(draw(state, id));
            }
            // A used device whose sheet does not show pressed at what it could not see.
            if state.inputs().shown().is_none_or(|d| d.id != id) {
                return Effects::none();
            }
            // With no target drawn it counts for nothing; a draw that was refused is asked again.
            if hit == Hit::Beside && !state.target_drawn() {
                return draw(state, id);
            }
            let t = state.inputs_mut().tapped(id, hit);
            tried(state, t, true, id)
        }
        Msg::Aimed(drawn) => {
            state.set_target_drawn(drawn);
            Effects::none()
        }
        // Enter from a trusted keyboard lets in the pointer whose Enter line shows, as Use this
        // pointer does, once the line has shown and the keyboard been quiet for
        // `ENTER_QUIET_MS` since the line came on top and since the key before (any key the
        // runtime received); an earlier Enter does nothing, and every key starts the wait again.
        Msg::SheetKey { enter } => {
            match state.enter_key(cx.view.clock.now_ms, cx.view.clock.prev_key_ms) {
                Some((id, true)) if enter => believe(state, id),
                _ => Effects::none(),
            }
        }
        // `update` starts or ends the Enter line's wait after this, by what it was told.
        Msg::OnTop(on) => {
            state.set_on_top(on);
            Effects::none()
        }
        Msg::Used(id) => used(state, id).and(draw(state, id)),
        Msg::Gone(id) => {
            state.inputs_mut().gone(id);
            state.ask(id, false);
            input_sheet(state)
        }
        Msg::Trust { pointer, keyboard } => {
            let (_, changed) = state.inputs_mut().set_trust(pointer, keyboard);
            if changed {
                decided(state).and(input_sheet(state))
            } else {
                Effects::none()
            }
        }
        Msg::Drawn { id, bytes } => {
            state.ask(id, false);
            // A device that has gone takes no answer; no randomness leaves it waiting for the
            // next time it acts.
            if let Ok(bytes) = bytes {
                state.inputs_mut().coded(id, bytes.expose());
            }
            Effects::none()
        }
    }
}
