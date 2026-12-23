use faraday_kernel::FactsChanged;
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};
use faraday_port::storage::StickId;
use faraday_text::Text;

use crate::arrive::{self, Fx};
use crate::kept::{LOOKED, Looked, RECEIPT, RENAMED, Renamed};
use crate::state::{Origin, Reading, Receipt, Sheet};
use crate::wait::{WRITE_WAITING, WriteWait};
use crate::{
    Msg, Out, Press, State, StickVisit, copy, file_menu, pills, same_ask, stick_name, ticks, write,
};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// A visit with no stick in.
    NoStick,
    /// A visit from any page but Add a key, while a key or secret is held.
    SecretHeld,
    /// A signed message's file chosen to write while its key waits for its backup: held back.
    MessageHeld,
    /// The last stick went out: said as a note, not a refusal.
    Removed {
        /// The medium that was pulled: a card says "Card or stick".
        medium: faraday_port::values::Medium,
        /// The keys the pull loaded: none says the removal alone.
        keys: usize,
    },
}

impl Feature for StickVisit {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let waiting = carried.take::<WriteWait>(WRITE_WAITING);
        let mut state = State::new(waiting);
        state.looked = carried.take::<Looked>(LOOKED).is_some();
        state.receipt = carried.take::<Receipt>(RECEIPT);
        state.renamed = carried
            .take::<Renamed>(RENAMED)
            .map(|r| r.0)
            .unwrap_or_default();
        (state, Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(press) => press_of(state, press, cx),
            Msg::Visit(origin) => {
                state.for_key = origin == Origin::AddKey;
                // A page's Bring in names the first stick listed (`stick_way::bring_in`): that one
                // is shown, not another shown before.
                if origin == Origin::Elsewhere && state.shown != 0 {
                    crate::ticks::show(state, cx, 0);
                }
                Effects::none().out(Out::Asked)
            }
            Msg::OutRenamed { from, to } => {
                state.renamed.retain(|n| *n != from && *n != to);
                state.renamed.push(to);
                Effects::none()
            }
            Msg::ForKey => {
                state.for_key = true;
                Effects::none()
            }
            Msg::Pull => {
                if cx.view.facts.stick_in() {
                    state.sheet = Some(Sheet::Pull);
                }
                Effects::none()
            }
            Msg::Camera(on) => {
                state.camera = on;
                if on {
                    Effects::none()
                } else {
                    arrive::release_held(state, cx)
                }
            }
            Msg::Read { ask, bytes } => copy::read(state, &ask, bytes, cx),
            Msg::Codes { ask, codes } => copy::codes(state, &ask, codes, cx),
            Msg::Hashed { ask, sha } => same_ask::hashed(state, &ask, sha, cx),
            Msg::Key(key) => {
                if !state.asks.is_empty() {
                    // The sheet over the page takes no typing.
                    Effects::none()
                } else if state.naming() {
                    stick_name::typed(state, key, cx)
                } else {
                    file_menu::typed(state, key, cx)
                }
            }
            Msg::Named { label, done, .. } => stick_name::named(state, label, done),
            Msg::Renamed {
                stick,
                from,
                to,
                done,
            } => file_menu::renamed(state, cx, &stick, from, to, done),
            Msg::Detailed { ticket, sha } => file_menu::detailed(state, ticket, sha),
            Msg::Took { send, bytes } => write::took(state, send, bytes, cx),
            Msg::Wrote { sent, how } => write::wrote(state, &sent, how, cx),
            Msg::TakeWrite(names) => write::take_write(state, &names, cx),
            Msg::LockWrite { names, from } => write::lock_write(state, &names, from, cx),
            Msg::NotLocked => {
                write::drop_wait(state);
                Effects::none()
            }
            Msg::Put {
                ask,
                own,
                load,
                size,
                from,
                kept,
            } => {
                let read = Reading {
                    ask,
                    own,
                    load,
                    unticked: false,
                };
                copy::put_answer(state, &read, size, from, kept, cx)
            }
            Msg::Marked => Effects::none(),
            Msg::Removed { keys } => Effects::none().note(Refusal::Removed {
                medium: cx.view.facts.medium,
                keys,
            }),
            Msg::Deleted { stick, name } => deleted(state, &stick, &name, cx),
            Msg::Unprotected {
                stick,
                label,
                names,
            } => {
                crate::left::note(state, &stick, label, names);
                Effects::none()
            }
            Msg::Settings(text) => write::settings_text(state, &text, cx),
            Msg::SettingsWritten { ask, sha, how } => {
                write::settings_written(state, &ask, &sha, how, cx)
            }
            Msg::Said(line) => {
                state.log.push(line);
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // Replace and Keep both act only with their sheet.
            Notice::Left => {
                state.for_key = false;
                if matches!(
                    state.sheet,
                    Some(Sheet::Taken | Sheet::WriteOut | Sheet::File)
                ) {
                    state.sheet = None;
                }
                state.menu = None;
                file_menu::close(state);
                // A page left with the Write out sheet up gives its kept write up.
                write::drop_wait(state);
                write::close_taken(state);
                Effects::none()
            }
            // No secret is shown by this feature.
            Notice::Hide => Effects::none(),
            Notice::Shared(_) => {
                // A file that went from the Outbox is no longer chosen, nor one renamed.
                let outbox = cx.view.session.outbox();
                state
                    .renamed
                    .retain(|n| outbox.iter().any(|f| f.name == *n));
                state
                    .out
                    .retain(|n| outbox.iter().any(|f| faraday_fat::same_name(&f.name, n)));
                Effects::none()
            }
            // Every fact (the clock's tick once a second among them) is a moment the loads kept
            // for the self-test may go on.
            Notice::Facts(changed) => match changed {
                FactsChanged::Sticks => {
                    arrive::sticks_changed(state, cx).and(arrive::load_waiting(state, cx))
                }
                FactsChanged::Display
                | FactsChanged::Cameras
                | FactsChanged::Time
                | FactsChanged::Downloads
                | FactsChanged::System => arrive::load_waiting(state, cx),
            },
            // A lock that stopped at the seal: the write kept for it is undone.
            Notice::LockStopped => {
                state.lock_to_write = None;
                Effects::none()
            }
        }
    }

    fn refuses(_state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Visit(origin) => {
                if view.facts.sticks.listed.is_empty() {
                    return Some(Refusal::NoStick);
                }
                let held = view.facts.holds.kept || view.facts.holds.typed;
                (*origin == Origin::Elsewhere && held).then_some(Refusal::SecretHeld)
            }
            // Delete files is offered on a usable stick only: no key or secret held, nothing
            // typed, a clean process (the visit's own `usable`).
            Msg::Press(Press::DeleteFiles(stick) | Press::DeleteUnprotected(stick)) => {
                let is_in = view.facts.sticks.listed.iter().any(|s| s.id == *stick);
                unusable(is_in, view)
            }
            Msg::Press(Press::DeleteOne) => unusable(!view.facts.sticks.listed.is_empty(), view),
            Msg::Press(_)
            | Msg::ForKey
            | Msg::Pull
            | Msg::Camera(_)
            | Msg::Read { .. }
            | Msg::Codes { .. }
            | Msg::Hashed { .. }
            | Msg::Key(_)
            | Msg::Renamed { .. }
            | Msg::OutRenamed { .. }
            | Msg::Named { .. }
            | Msg::Detailed { .. }
            | Msg::Took { .. }
            | Msg::Wrote { .. }
            | Msg::TakeWrite(_)
            | Msg::LockWrite { .. }
            | Msg::NotLocked
            | Msg::Put { .. }
            | Msg::Marked
            | Msg::Deleted { .. }
            | Msg::Unprotected { .. }
            | Msg::Said(..)
            | Msg::Settings(_)
            | Msg::SettingsWritten { .. }
            | Msg::Removed { .. } => None,
        }
    }

    fn carry(state: &mut State, into: &mut Carried) {
        // The popup and the sheet of a stick's file go with the lock, as their state does.
        file_menu::close(state);
        // The idle lock gives the write up: no one is there to see it written.
        let wait = state.lock_to_write.take();
        if let Some(wait) = wait.filter(|_| !into.idle()) {
            into.put(WRITE_WAITING, &wait);
        }
        if state.looked {
            into.put(LOOKED, &Looked);
        }
        if let Some(receipt) = &state.receipt {
            into.put(RECEIPT, receipt);
        }
        if !state.renamed.is_empty() {
            into.put(RENAMED, &Renamed(state.renamed.clone()));
        }
    }
}

/// Why nothing is deleted from a stick, which `is_in` or not; none where it may be.
fn unusable(is_in: bool, view: &View<'_>) -> Option<Refusal> {
    let held = view.facts.holds.kept || view.facts.holds.typed;
    if !is_in {
        return Some(Refusal::NoStick);
    }
    (held || !view.facts.clean).then_some(Refusal::SecretHeld)
}

/// A file of `stick` is gone: it leaves the notice of the secret files left on that stick, and,
/// when that is the stick shown, it is no longer chosen to copy or ticked by the person (`main`
/// kept a tick of the same name on another stick).
fn deleted(state: &mut State, stick: &StickId, name: &Text, cx: &Ctx<'_>) -> Fx {
    crate::left::gone(state, stick, name);
    state.same.forget(stick, name);
    let shown = cx.view.facts.sticks.listed.get(state.shown);
    if shown.is_none_or(|s| s.id == *stick) {
        state.inn.retain(|n| n != name);
        state.inn_own.retain(|n| n != name);
    }
    Effects::none()
}

fn press_of(state: &mut State, press: Press, cx: &Ctx<'_>) -> Fx {
    match press {
        Press::Pill(n) => {
            let folders = !cx.view.facts.abilities.names_sticks;
            match pills::pressed(n, folders) {
                Some(order) => Effects::none().order(order),
                None => Effects::none(),
            }
        }
        Press::In(stick, name) => {
            // A file that is not read cannot be ticked.
            let read = ticks::shown(state, &stick, cx).is_some_and(|s| {
                let file = s.files.iter().find(|(n, _)| *n == name);
                file.is_some_and(|(n, size)| ticks::unread_why(s, n, *size).is_none())
            });
            if read {
                let on = !state.inn.contains(&name);
                ticks::tick(state, &stick, &name, on);
            }
            Effects::none()
        }
        Press::Out(file) => {
            // A file in a backup is listed and not ticked (`main`'s `in_the_backup`).
            let outbox = cx.view.session.outbox();
            if let Some(f) = (outbox.iter())
                .filter(|f| f.id == file)
                .find(|f| !cx.view.facts.held_files.holds(&f.name))
            {
                toggle(&mut state.out, &f.name);
            }
            Effects::none()
        }
        Press::Stick(stick) => {
            let listed = &cx.view.facts.sticks.listed;
            if let Some(at) = listed.iter().position(|s| s.id == stick) {
                ticks::show(state, cx, at);
                return same_ask::ask(state, cx);
            }
            Effects::none()
        }
        Press::OutAll => {
            out_all(state, cx);
            Effects::none()
        }
        Press::Settings => {
            // The row stands only while a choice differs from the boot stick's file.
            if cx.view.settings.differs_from_stick {
                state.settings = Some(!state.settings_on(&cx.view));
            }
            Effects::none()
        }
        Press::InAll(stick) => {
            if ticks::shown(state, &stick, cx).is_some() {
                for name in state.inn.clone() {
                    ticks::tick(state, &stick, &name, false);
                }
            }
            Effects::none()
        }
        Press::Inbox(file) => {
            let held = ticks::held_on_stick(state, &cx.view);
            let name = cx
                .view
                .session
                .inbox()
                .iter()
                .find(|f| f.id == file)
                .filter(|f| !f.secret && !held.contains(&f.name))
                .map(|f| f.name.clone());
            if let Some(name) = name {
                toggle(&mut state.from_inbox, &name);
            }
            Effects::none()
        }
        Press::Lock => Effects::none().out(Out::Lock),
        Press::SignAnother => Effects::none().out(Out::Files),
        Press::PowerOff => Effects::none().out(Out::PowerOff),
        // Refused where the stick is not in.
        Press::DeleteFiles(stick) => Effects::none().out(Out::DeleteFiles(stick, Vec::new())),
        // The names the notice gives now; a notice gone since the press opens nothing.
        Press::DeleteUnprotected(stick) => {
            match state.unprotected.iter().find(|u| u.stick == stick) {
                Some(u) => Effects::none().out(Out::DeleteFiles(stick, u.names.clone())),
                None => Effects::none(),
            }
        }
        Press::FileMenu(id) => Effects::none().out(Out::FileMenu(id)),
        Press::FileFirst(id) => Effects::none().out(Out::FileFirst(id)),
        Press::Menu(on, i, pressed) => {
            // The settings file has no menu; a place the listing gave no file, or has since given
            // another file, opens nothing (F328 point 9).
            let stick = cx.view.facts.sticks.listed.iter().find(|s| s.id == on);
            let file = stick.and_then(|s| Some((s, &s.files.get(usize::from(i))?.0)));
            let same = |n: &Text| *n == pressed && !crate::arrive::is_settings(n);
            if let Some((stick, name)) = file.filter(|(_, n)| same(n)) {
                state.menu = Some((stick.id.clone(), name.clone()));
                state.sheet = Some(Sheet::File);
            }
            Effects::none()
        }
        Press::DeleteOne => {
            let menu = state.menu.take();
            if state.sheet == Some(Sheet::File) {
                state.sheet = None;
            }
            // Only while the stick it was opened on still lists the file.
            let listed = &cx.view.facts.sticks.listed;
            match menu.filter(|(id, name)| on_stick(listed, id, name)) {
                Some((id, name)) => Effects::none().out(Out::DeleteFiles(id, vec![name])),
                None => Effects::none(),
            }
        }
        Press::Rename => file_menu::open_rename(state, cx),
        Press::RenameField => Effects::none(),
        Press::RenameName(p) => {
            if let Some(r) = state.rename.as_mut() {
                let _ =
                    faraday_text_field::update(&mut r.stem, faraday_text_field::Msg::Press(p), cx);
            }
            Effects::none()
        }
        Press::RenameKey(t) => file_menu::typed(state, t.key, cx),
        Press::RenameGo => file_menu::go(state, cx),
        Press::StickName(stick) => stick_name::open(state, &stick, cx),
        Press::StickNameField => Effects::none(),
        Press::StickNameKey(t) => stick_name::typed(state, t.key, cx),
        Press::StickNameGo => stick_name::go(state, cx),
        Press::Details => file_menu::open_details(state, cx),
        // From Add a key, Import is for the key file: it loads at the pull.
        Press::Copy(stick) if state.for_key => copy::copy_load(state, &stick, cx),
        Press::Copy(stick) => {
            state.sign = None;
            copy::copy(state, &stick, false, cx)
        }
        Press::CopyLoad(stick) => copy::copy_load(state, &stick, cx),
        Press::Write(stick) => write::ask(state, &stick, cx, None),
        Press::Replace(stick) => write::answer_taken(state, &stick, cx, true),
        Press::KeepBoth(stick) => write::answer_taken(state, &stick, cx, false),
        Press::Overwrite(stick, file) => write::answer_name(state, (&stick, file), true, cx),
        Press::Beside(stick, file) => write::answer_name(state, (&stick, file), false, cx),
        Press::LoadText => copy::text_answer(state, true),
        Press::LeaveText => copy::text_answer(state, false),
        Press::Cancel => {
            match state.sheet {
                Some(Sheet::NameTaken) => write::cancel_name(state, cx),
                Some(Sheet::Pull) => {
                    state.taken.clear();
                    write::give_up(state);
                    state.sheet = None;
                    return Effects::none().out(Out::PullGivenUp);
                }
                Some(Sheet::Taken) => write::close_taken(state),
                Some(Sheet::WriteOut) => {
                    // A lock cancelled writes nothing by itself later.
                    write::give_up(state);
                    state.sheet = None;
                }
                Some(Sheet::File) => {
                    state.menu = None;
                    state.sheet = None;
                }
                Some(Sheet::Rename | Sheet::Details) => file_menu::close(state),
                Some(Sheet::StickName) => stick_name::close(state),
                None => {}
            }
            Effects::none()
        }
    }
}

/// Whether the stick `id` is listed and holds the file `name`.
pub(crate) fn on_stick(
    listed: &[faraday_port::storage::StickInfo],
    id: &faraday_port::storage::StickId,
    name: &faraday_text::Text,
) -> bool {
    listed
        .iter()
        .any(|s| s.id == *id && s.files.iter().any(|(n, _)| n == name))
}

fn toggle(list: &mut Vec<faraday_text::Text>, name: &faraday_text::Text) {
    if let Some(at) = list.iter().position(|n| n == name) {
        list.remove(at);
    } else {
        list.push(name.clone());
    }
}

/// Select all of In Faraday: the settings file where its row stands, every Outbox file but an
/// unprotected secret, and every Inbox file that is no secret and not on the stick already; or
/// none, where all of those are chosen.
fn out_all(state: &mut State, cx: &faraday_kernel::Ctx<'_>) {
    let held = ticks::held_on_stick(state, &cx.view);
    let out: Vec<faraday_text::Text> = cx
        .view
        .session
        .outbox()
        .iter()
        .filter(|f| !f.secret)
        .filter(|f| !cx.view.facts.held_files.holds(&f.name))
        .map(|f| f.name.clone())
        .collect();
    let inbox: Vec<faraday_text::Text> = cx
        .view
        .session
        .inbox()
        .iter()
        .filter(|f| !f.secret && !held.contains(&f.name))
        .map(|f| f.name.clone())
        .collect();
    let settings = cx.view.settings.differs_from_stick;
    let every = out.iter().all(|n| state.out.contains(n))
        && inbox.iter().all(|n| state.from_inbox.contains(n))
        && (!settings || state.settings_on(&cx.view));
    if every {
        state.out.clear();
        state.from_inbox.retain(|n| !inbox.contains(n));
        state.settings = Some(false);
    } else {
        state.settings = Some(settings);
        for n in out {
            if !state.out.contains(&n) {
                state.out.push(n);
            }
        }
        for n in inbox {
            if !state.from_inbox.contains(&n) {
                state.from_inbox.push(n);
            }
        }
    }
}
