use faraday_kernel::{Carried, Ctx, Effects, FactsChanged, Feature, Notice, Public, View};
use faraday_port::Failure;
use faraday_port::storage::{self, Room, StickId, Wiped, Zeroing as Step};
use faraday_text::Text;

use crate::msg::{Said, What, Why};
use crate::rules::{being_imported, holds, import_reads};
use crate::state::{Delete, Wiping, Zero};
use crate::{Msg, Out, Press, State, Zeroing};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The boot import still reads a file this would delete, or the stick this would empty.
    BeingImported,
    /// A vault, a vault's key file, the free space or the whole partition is a hold, not a tap.
    NeedsHold,
}

type Fx = Effects<Msg, Out>;

impl Feature for Zeroing {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Fx) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Fx {
        match msg {
            Msg::Press(press) => pressed(state, press, cx),
            Msg::Open { stick, chosen } => open(state, &stick, chosen, cx),
            Msg::Reading(reading) => {
                state.set_reading(reading);
                Effects::none()
            }
            Msg::Space { ticket, room } => space(state, ticket, room),
            Msg::Wiped {
                ticket,
                stick,
                name,
                done,
            } => wiped(state, ticket, stick, name, done),
            Msg::Emptied { ticket, done } => emptied(state, ticket, done),
            Msg::Step { ticket, done } => stepped(state, ticket, done, cx),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match notice {
            Notice::Left => {
                state.set_ask(None);
                Effects::none()
            }
            Notice::Hide | Notice::Shared(_) | Notice::LockStopped => Effects::none(),
            Notice::Facts(changed) => match changed {
                FactsChanged::Sticks => sticks_changed(state, cx),
                FactsChanged::Display
                | FactsChanged::Cameras
                | FactsChanged::Time
                | FactsChanged::Downloads
                | FactsChanged::System => Effects::none(),
            },
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Go) => {
                if being_imported(state) {
                    Some(Refusal::BeingImported)
                } else if holds(
                    state,
                    &view.facts.sticks.listed,
                    view.vaults.key_files_used(),
                ) {
                    Some(Refusal::NeedsHold)
                } else {
                    None
                }
            }
            Msg::Press(Press::Held) => being_imported(state).then_some(Refusal::BeingImported),
            Msg::Open { stick, chosen } => chosen
                .iter()
                .any(|n| import_reads(state, stick, Some(n)))
                .then_some(Refusal::BeingImported),
            Msg::Press(
                Press::Pick(_)
                | Press::Files
                | Press::Free
                | Press::Whole
                | Press::Passes(_)
                | Press::Cancel
                | Press::Stop,
            )
            | Msg::Reading(_)
            | Msg::Space { .. }
            | Msg::Wiped { .. }
            | Msg::Emptied { .. }
            | Msg::Step { .. } => None,
        }
    }
}

fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) -> Fx {
    match press {
        Press::Pick(k) => {
            pick(state, k, cx);
            Effects::none()
        }
        Press::Files => choose(state, What::Files),
        Press::Free => choose(state, What::Free),
        Press::Whole => choose(state, What::Whole),
        Press::Passes(n) => {
            if let Some(d) = state.ask_mut() {
                d.passes = n.clamp(1, 2);
            }
            Effects::none()
        }
        Press::Go | Press::Held => go(state, cx),
        Press::Cancel => {
            state.set_ask(None);
            Effects::none()
        }
        Press::Stop => {
            if let Some(z) = state.zeroing_mut() {
                z.stop = true;
            }
            Effects::none()
        }
    }
}

fn choose(state: &mut State, what: What) -> Fx {
    if let Some(d) = state.ask_mut() {
        d.what = what;
    }
    Effects::none()
}

/// A file ticked or unticked, by its place on the stick.
fn pick(state: &mut State, k: usize, cx: &Ctx<'_>) {
    let Some(d) = state.ask_mut() else { return };
    let Some(name) = cx
        .view
        .facts
        .sticks
        .listed
        .iter()
        .find(|s| s.id == d.stick)
        .and_then(|s| s.files.get(k))
        .map(|(n, _)| n.clone())
    else {
        return;
    };
    d.what = What::Files;
    match d.chosen.iter().position(|n| *n == name) {
        Some(p) => {
            d.chosen.remove(p);
        }
        None => d.chosen.push(name),
    }
}

/// The sheet, on the stick named, asking it for its space. Nothing while zeroing runs or when
/// the stick is not there.
fn open(state: &mut State, stick: &StickId, chosen: Vec<Text>, cx: &Ctx<'_>) -> Fx {
    if state.zeroing().is_some() {
        return Effects::none();
    }
    let Some(info) = cx.view.facts.sticks.listed.iter().find(|s| s.id == *stick) else {
        return Effects::none();
    };
    let mut names: Vec<Text> = Vec::new();
    for n in chosen {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let ticket = state.next_ticket();
    state.set_ask(Some(Delete {
        ticket,
        stick: stick.clone(),
        label: info.label.clone(),
        what: What::Files,
        chosen: names,
        passes: 1,
        space: None,
    }));
    Effects::none().ask(
        storage::Space {
            stick: stick.clone(),
        },
        ticket,
        |ticket, room| Msg::Space { ticket, room },
    )
}

/// The sheet's button: the files deleted, or zeroing begun.
fn go(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let Some(d) = state.take_ask() else {
        return Effects::none();
    };
    let serial = cx
        .view
        .facts
        .sticks
        .listed
        .iter()
        .find(|s| s.id == d.stick)
        .and_then(|s| s.serial);
    match d.what {
        What::Files => {
            let mut fx = Effects::none();
            for name in d.chosen {
                state.wiping_mut().push(Wiping {
                    ticket: d.ticket,
                    stick: d.stick.clone(),
                    name: name.clone(),
                    label: d.label.clone(),
                    serial,
                });
                fx = fx.ask(
                    storage::Wipe {
                        stick: d.stick.clone(),
                        name: name.clone(),
                    },
                    (d.ticket, d.stick.clone(), name),
                    |(ticket, stick, name), done| Msg::Wiped {
                        ticket,
                        stick,
                        name,
                        done,
                    },
                );
            }
            fx
        }
        What::Free | What::Whole => {
            let whole = d.what == What::Whole;
            state.set_zeroing(Some(Zero {
                ticket: d.ticket,
                stick: d.stick.clone(),
                label: d.label,
                whole,
                passes: if whole { d.passes.clamp(1, 2) } else { 1 },
                pass: 1,
                next: 2,
                total: 0,
                stop: false,
                since: None,
                emptied: !whole,
                serial,
            }));
            if whole {
                Effects::none().ask(
                    storage::MakeEmpty { stick: d.stick },
                    d.ticket,
                    |ticket, done| Msg::Emptied { ticket, done },
                )
            } else {
                zero_from(d.stick, d.ticket, 2)
            }
        }
    }
}

/// The next step of zeroing, from cluster `from`.
fn zero_from(stick: StickId, ticket: u32, from: u32) -> Fx {
    Effects::none().ask(storage::ZeroFree { stick, from }, ticket, |ticket, done| {
        Msg::Step { ticket, done }
    })
}

/// The stick's space, for the sheet that asked: another sheet's or none's is dropped.
fn space(state: &mut State, ticket: u32, room: Result<Room, Failure>) -> Fx {
    if let (Some(d), Ok(room)) = (state.ask_mut().filter(|d| d.ticket == ticket), room) {
        d.space = Some((room.free, room.size));
    }
    Effects::none()
}

/// A file's delete answered: a failure logs the reason and leaves the file; a success is told to
/// the areas that kept the name, and logged.
fn wiped(
    state: &mut State,
    ticket: u32,
    stick: StickId,
    name: Text,
    done: Result<Wiped, Failure>,
) -> Fx {
    let waiting = state
        .wiping_mut()
        .iter()
        .position(|w| w.ticket == ticket && w.stick == stick && w.name == name);
    let Some(at) = waiting else {
        return Effects::none();
    };
    let Wiping { label, serial, .. } = state.wiping_mut().remove(at);
    match done {
        Ok(how) => {
            let zeroed = matches!(how, Wiped::Zeroed);
            let said = if zeroed {
                Said::Deleted(name.clone())
            } else {
                Said::NameOnly(name.clone())
            };
            Effects::none()
                .out(Out::Deleted {
                    stick,
                    label,
                    serial,
                    name,
                    zeroed,
                })
                .out(Out::Log(said, true))
        }
        Err(why) => Effects::none().out(Out::Log(Said::NotDeleted(name, (&why).into()), false)),
    }
}

/// The partition was made empty: the copies the backup flow wrote on it are gone, whatever
/// follows, and the zeroing of it begins.
fn emptied(state: &mut State, ticket: u32, done: Result<(), Failure>) -> Fx {
    let Some(z) = state
        .zeroing_mut()
        .filter(|z| z.ticket == ticket && z.whole && !z.emptied)
    else {
        return Effects::none();
    };
    match done {
        Ok(()) => {
            z.emptied = true;
            let out = Out::Emptied {
                stick: z.stick.clone(),
                label: z.label.clone(),
                serial: z.serial,
            };
            if z.stop {
                // Stop pressed while the partition was being emptied: no step follows.
                let percent = z.percent();
                return Effects::none()
                    .out(out)
                    .and(end(state, Said::Stopped(percent), false));
            }
            let (stick, ticket) = (z.stick.clone(), z.ticket);
            Effects::none().out(out).and(zero_from(stick, ticket, 2))
        }
        Err(why) => fail(state, Why::Failed((&why).into())),
    }
}

/// A step's answer: the next step, the next pass, or the end.
fn stepped(state: &mut State, ticket: u32, done: Result<Step, Failure>, cx: &Ctx<'_>) -> Fx {
    let now = cx.view.clock.now_ms;
    let Some(z) = state
        .zeroing_mut()
        .filter(|z| z.ticket == ticket && z.emptied)
    else {
        return Effects::none();
    };
    let step = match done {
        Ok(step) => step,
        Err(why) => return fail(state, Why::Failed((&why).into())),
    };
    z.next = step.next;
    z.total = z.total.max(step.total);
    if z.since.is_none() && step.total > 0 {
        z.since = Some((now, step.next));
    }
    let percent = z.percent();
    if z.stop {
        return end(state, Said::Stopped(percent), false);
    }
    if step.done && z.pass < z.passes {
        z.pass += 1;
        z.next = 2;
        z.since = None;
        return zero_from(z.stick.clone(), z.ticket, 2);
    }
    if step.done {
        let said = match (z.whole, z.passes) {
            (false, _) => Said::FreeZeroed(z.label.clone()),
            (true, 1) => Said::PartitionZeroed(z.label.clone()),
            (true, n) => Said::PartitionPasses(z.label.clone(), n),
        };
        return end(state, said, true);
    }
    zero_from(z.stick.clone(), z.ticket, z.next)
}

/// Zeroing failed or its stick went. A whole wipe that fails before the partition was emptied,
/// or whose stick is pulled, may have emptied the FATs: its copies are not trusted.
fn fail(state: &mut State, why: Why) -> Fx {
    let Some(z) = state.zeroing() else {
        return Effects::none();
    };
    let mut fx = Effects::none();
    if z.whole && !z.emptied {
        fx = fx.out(Out::Emptied {
            stick: z.stick.clone(),
            label: z.label.clone(),
            serial: z.serial,
        });
    }
    let percent = z.percent();
    fx.and(end(state, Said::StoppedBy(percent, why), false))
}

fn end(state: &mut State, said: Said, ok: bool) -> Fx {
    state.set_zeroing(None);
    Effects::none().out(Out::Log(said, ok))
}

/// The sticks changed: the stick of the sheet or of zeroing gone ends them.
fn sticks_changed(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let here = |id: &StickId| cx.view.facts.sticks.listed.iter().any(|s| s.id == *id);
    if state.ask().is_some_and(|d| !here(&d.stick)) {
        state.set_ask(None);
    }
    if state.zeroing().is_some_and(|z| !here(&z.stick)) {
        return fail(state, Why::Pulled(cx.view.facts.medium.into()));
    }
    Effects::none()
}
