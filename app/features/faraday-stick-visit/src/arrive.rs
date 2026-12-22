//! A stick arriving and leaving (`main`'s `stick/events.rs`): the listing and the kernel's view of
//! attached storage come as one notice; this feature tells them apart by what it saw last.

use faraday_kernel::{Ctx, Effects, FileId, SelfTest};
use faraday_port::storage::{StickId, StickInfo};
use faraday_text::{Text, text};

use crate::state::{Logged, Reading, Sheet, State, Why};
use crate::{Msg, Out};

pub(crate) type Fx = Effects<Msg, Out>;

/// A stick told from another: by its FAT volume serial; a folder the host lists has none, and is
/// told by where it is.
#[must_use]
pub fn identity(stick: &StickInfo) -> Text {
    match stick.serial {
        Some(s) => text!("{s:08x}"),
        None => text!("id:{}", stick.id.0.as_str()),
    }
}

/// What is held that a lock would lose or wipe: a key store or open vault, or a secret on its way.
#[must_use]
pub(crate) fn holds_secret(cx: &Ctx<'_>) -> bool {
    let holds = cx.view.facts.holds;
    holds.kept || holds.typed
}

/// The listing or the kernel's view of attached storage changed. What a pull ended is said after
/// what the listing brings, which begins the log anew.
pub(crate) fn sticks_changed(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let listed = &cx.view.facts.sticks.listed;
    let is_in = |id: &StickId| listed.iter().any(|s| s.id == *id);
    // A file read from a stick that left is not waited for: its answer may come after another
    // stick, or the same one, is in its place.
    let (reading, lost): (Vec<Reading>, Vec<Reading>) = std::mem::take(&mut state.reading)
        .into_iter()
        .partition(|r| is_in(&r.ask.stick));
    state.reading = reading;
    let mut said = crate::write::pulled(state, is_in);
    said.extend(
        (lost.into_iter().filter(|r| !r.unticked)).map(|r| Logged::NotRead(r.ask.name, Why::Gone)),
    );
    let fx = listing_changed(state, cx);
    state.log.extend(said);
    fx
}

fn listing_changed(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let facts = &cx.view.facts.sticks;
    let ids: Vec<StickId> = facts.listed.iter().map(|s| s.id.clone()).collect();
    let before = std::mem::replace(&mut state.seen, ids.clone());
    let was_attached = std::mem::replace(&mut state.attached, facts.attached);
    let had = !before.is_empty() || was_attached;
    // A write kept for a lock names its stick: with that stick pulled it is given up (`main`'s
    // `nothing_in_the_way` set `lock_to_write` to none), for a stick of the same place is not the
    // one the person chose to write to. A spend's own is not: it may name the stick its PSBT came
    // from, which is out, and goes with the sheet that asks (`Msg::NotLocked`).
    let named = state
        .lock_to_write
        .as_ref()
        .filter(|w| !w.spend)
        .and_then(|w| w.stick.as_ref());
    if named.is_some_and(|n| !facts.listed.iter().any(|s| identity(s) == *n)) {
        crate::write::drop_wait(state);
    }
    if before.iter().any(|b| !ids.contains(b)) {
        // A stick left: a hash or a compare asked of it may answer for what is plugged in next.
        // Every answer in flight is dropped by its ticket, so every file is asked again, a
        // stick that stayed in as well.
        state.same_ticket = state.same_ticket.wrapping_add(1);
        state.same.forget_asks();
    }
    state.same.keep(&ids);
    state.unprotected.retain(|u| ids.contains(&u.stick));
    // The stick shown stays shown, wherever the listing has it now. With it gone its ticks go too:
    // the next one's files of the same names were not ticked.
    let was = before.get(state.shown);
    let at = was.and_then(|w| ids.iter().position(|i| i == w));
    state.shown = at.unwrap_or(0);
    if at.is_none() {
        state.inn.clear();
        state.inn_own.clear();
    }
    // The Already on the stick sheet goes with the stick it asks about: its answer would be for
    // the files of another.
    if state.taken_on.as_ref().is_some_and(|t| !ids.contains(t)) {
        crate::write::close_taken(state);
    }
    let names: Vec<&Text> = facts
        .listed
        .get(state.shown)
        .map(|s| s.files.iter().map(|(n, _)| n).collect())
        .unwrap_or_default();
    // A file's menu goes with its file, or with the stick it was opened on.
    let menu = state.menu.as_ref();
    if menu.is_some_and(|(id, name)| !crate::update::on_stick(&facts.listed, id, name)) {
        state.menu = None;
        if state.sheet == Some(Sheet::File) {
            state.sheet = None;
        }
    }
    crate::file_menu::follow(state, &facts.listed);
    crate::stick_name::follow(state, &facts.listed);
    state.inn.retain(|n| names.contains(&n));
    state.inn_own.retain(|n| names.contains(&n));
    let mut fx = crate::same_ask::ask(state, cx);
    if ids.is_empty() {
        if !facts.attached {
            // Nothing is in the way now: what waited on the stick carries on.
            state.held = false;
            return fx.and(nothing_in_the_way(state, had, cx));
        }
        if !was_attached {
            // Storage the kernel shows, not listed: held back while the camera is on, else any
            // other than a clean process locks first.
            if state.camera {
                state.held = true;
            } else if !cx.view.facts.clean {
                fx = fx.out(Out::LockFirst);
            }
        }
        return fx;
    }
    if ids == before {
        return fx.and(release_held(state, cx));
    }
    // A stick arriving while the camera is on is held back, and arrives when the camera is off:
    // the scanner is never replaced with its camera still on.
    if state.camera {
        state.held = true;
        return fx;
    }
    fx.and(arrived(state, cx))
}

/// The last thing in the way is gone. `had` is whether something was in the way before.
fn nothing_in_the_way(state: &mut State, had: bool, cx: &Ctx<'_>) -> Fx {
    // The Pull sheet waited for this: the press it was raised for carries on.
    let resume = if state.sheet == Some(Sheet::Pull) {
        state.sheet = None;
        Effects::none().out(Out::Resume)
    } else {
        Effects::none()
    };
    if had {
        // The parent closes the Lock sheet the stick raised, goes back to the flow the visit
        // began on, loads what Import and load brought, and says "Stick removed" with the keys
        // the pull loaded (`Msg::Removed`).
        let mut load = std::mem::take(&mut state.load_after);
        // Keys may load only once the self-test has passed: what Import and load brought waits
        // for it, and loads then (`load_waiting`), rather than staying in the Inbox unloaded.
        if !matches!(cx.view.facts.selftest, SelfTest::Passed) {
            for id in load.drain(..) {
                if !state.load_waits.contains(&id) {
                    state.load_waits.push(id);
                }
            }
        }
        let for_key = std::mem::take(&mut state.for_key);
        Effects::none()
            .out(Out::Pulled { load, for_key })
            .and(resume)
    } else {
        resume
    }
}

/// What Import and load brought before the self-test passed is handed on once it has passed and
/// no stick is in, as the visit last saw them: the files the Inbox still holds, once. The loader
/// that takes them loads only where keys may load.
pub(crate) fn load_waiting(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let passed = matches!(cx.view.facts.selftest, SelfTest::Passed);
    let none_in = state.seen.is_empty() && !state.attached;
    if state.load_waits.is_empty() || !passed || !none_in {
        return Effects::none();
    }
    let inbox = cx.view.session.inbox();
    let load: Vec<FileId> = std::mem::take(&mut state.load_waits)
        .into_iter()
        .filter(|id| inbox.iter().any(|f| f.id == *id))
        .collect();
    if load.is_empty() {
        Effects::none()
    } else {
        Effects::none().out(Out::Load(load))
    }
}

/// A stick held back while the camera was on arrives once it is off.
pub(crate) fn release_held(state: &mut State, cx: &Ctx<'_>) -> Fx {
    if !state.held || state.camera {
        return Effects::none();
    }
    state.held = false;
    let facts = &cx.view.facts.sticks;
    if facts.listed.is_empty() {
        if facts.attached && !cx.view.facts.clean {
            return Effects::none().out(Out::LockFirst);
        }
        Effects::none()
    } else {
        arrived(state, cx)
    }
}

/// A stick arrived, or one held back is taken now. Only a clean process takes it; any other
/// locks first.
pub(crate) fn arrived(state: &mut State, cx: &Ctx<'_>) -> Fx {
    state.log.clear();
    if !cx.view.facts.clean {
        // The Lock card is what Files draws, and nothing waiting is written.
        state.write_waiting = None;
        // The sheet now coming names no file: its Lock writes nothing a Write out sheet named. A
        // spend's Lock and write was asked for, and stays.
        if state.lock_to_write.as_ref().is_some_and(|w| !w.spend) {
            crate::write::drop_wait(state);
        }
        return Effects::none().out(Out::LockFirst);
    }
    // The first look at the boot stick this power-on: only a clean process takes it, and a lock
    // carries that it was taken.
    let first_look = !state.looked;
    state.looked |= cx.view.facts.sticks.listed.iter().any(|s| s.boot);
    // What a visit ticks on its own; the Already on the stick sheet, while it is up, is answered
    // for the files it asked about.
    if state.sheet != Some(Sheet::Taken) {
        state.out = crate::ticks::default_out(state, cx);
    }
    crate::ticks::show(state, cx, state.shown);
    // The boot stick alone at its first look leaves the page as it is (`main`'s
    // `import_keeps_home`); the visit is still taken, so the stick's files wait in Files. After a
    // lock it is not the first look: Files opens on the stick still in.
    let sticks = &cx.view.facts.sticks.listed;
    let keeps_page = first_look && !sticks.is_empty() && sticks.iter().all(|s| s.boot);
    let shows = if keeps_page {
        Effects::none()
    } else {
        Effects::none().out(Out::Show)
    };
    shows
        .and(crate::write::write_waiting(state, cx))
        .and(crate::same_ask::ask(state, cx))
}

/// The settings file's name on a stick, for the row that says it differs.
pub const SETTINGS_FILE: &str = faraday_files::SETTINGS_FILE;

/// Faraday's own settings file, which a visit never lists as a file of the person's.
#[must_use]
pub fn is_settings(name: &str) -> bool {
    faraday_fat::same_name(name, faraday_files::SETTINGS_FILE)
}
