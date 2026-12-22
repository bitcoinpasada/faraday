//! A stick file's menu past Delete from the stick (F54; F328 point 9): Rename, asked of the disk
//! process for the stick the menu was opened on while that stick lists the file, and Details,
//! the file's size from the listing and its SHA-256 hashed by the disk process (`main`'s
//! `file_rename_go`, `file_renamed` and `file_hashed`).

use faraday_kernel::{Ctx, Effects, Underway};
use faraday_port::Failure;
use faraday_port::event::Key;
use faraday_port::storage::{Hash, Rename, Sha256, StickId, Unrenamed};
use faraday_text::Text;

use crate::arrive::Fx;
use crate::state::{Detailing, NotHashed, Renaming, Sheet};
use crate::update::on_stick;
use crate::{Logged, Msg, State, names};

/// The menu's file, while the stick it was opened on lists it; the menu goes either way.
fn menu_file(state: &mut State, cx: &Ctx<'_>) -> Option<(StickId, Text)> {
    let menu = state.menu.take();
    if state.sheet == Some(Sheet::File) {
        state.sheet = None;
    }
    menu.filter(|(id, name)| on_stick(&cx.view.facts.sticks.listed, id, name))
}

/// The menu's Rename: the popup opens on the name before its extension.
pub(crate) fn open_rename(state: &mut State, cx: &Ctx<'_>) -> Fx {
    if let Some((stick, from)) = menu_file(state, cx) {
        let (stem, ext) = names::split(from.as_str());
        let stem = faraday_text_field::Plain::filled(faraday_text_field::Rules::public(), stem);
        let ext = Text::of(ext);
        state.rename = Some(Renaming {
            stick,
            from,
            stem,
            ext,
            underway: Underway,
        });
        state.sheet = Some(Sheet::Rename);
    }
    Effects::none()
}

/// The menu's Details: the sheet opens with the size the listing gives, and the disk process is
/// asked for the file's SHA-256 under a new ticket.
pub(crate) fn open_details(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let Some((stick, name)) = menu_file(state, cx) else {
        return Effects::none();
    };
    let size = cx
        .view
        .facts
        .sticks
        .listed
        .iter()
        .find(|s| s.id == stick)
        .and_then(|s| s.files.iter().find(|(n, _)| *n == name))
        .map_or(0, |(_, size)| *size);
    let ticket = state.hashing.begin();
    state.details = Some(Detailing {
        stick: stick.clone(),
        name: name.clone(),
        size,
        sha: None,
        why: None,
    });
    state.sheet = Some(Sheet::Details);
    Effects::none().ask(Hash { stick, name }, ticket, |ticket, sha| Msg::Detailed {
        ticket,
        sha,
    })
}

/// The name the popup makes, `Ok(None)` for the file's own name (nothing to do and no line), else
/// why not.
pub(crate) fn checked(r: &Renaming) -> Result<Option<Text>, names::NameRefusal> {
    let to = names::checked(r.stem.secret().as_str(), r.ext.as_str())?;
    Ok((to != r.from.as_str()).then(|| Text::of(&to)))
}

/// The popup's Rename: a name that is not used, or is the file's own, does nothing and the popup
/// stays; else the popup closes and the disk process is asked, while the stick it was opened on
/// still lists the file. The disk process refuses a name another file of the stick has.
pub(crate) fn go(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let Some(Ok(Some(to))) = state.rename.as_ref().map(checked) else {
        return Effects::none();
    };
    let Some(r) = state.rename.take() else {
        return Effects::none();
    };
    if state.sheet == Some(Sheet::Rename) {
        state.sheet = None;
    }
    if !on_stick(&cx.view.facts.sticks.listed, &r.stick, &r.from) {
        return Effects::none();
    }
    let ask = Rename {
        stick: r.stick.clone(),
        from: r.from.clone(),
        to: to.clone(),
        // The copies of each vault this session has seen, so that a vault renamed onto another
        // copy of itself is answered as the same vault, not as a name taken.
        vaults: cx
            .view
            .vaults
            .copy_lists()
            .into_iter()
            .map(|list| list.into_iter().map(Sha256).collect())
            .collect(),
    };
    Effects::none().ask(ask, (r.stick, r.from, to), |(stick, from, to), done| {
        Msg::Renamed {
            stick,
            from,
            to,
            done,
        }
    })
}

/// The disk process's answer to a rename: the visit's log says it, and a tick of the file the
/// person gave stays with it under its new name, when the stick renamed on is the one whose ticks
/// the visit keeps (the one shown): another stick's file of the same name is never ticked by it.
pub(crate) fn renamed(
    state: &mut State,
    cx: &Ctx<'_>,
    stick: &StickId,
    from: Text,
    to: Text,
    done: Result<(), Unrenamed>,
) -> Fx {
    let line = match done {
        Ok(()) => {
            let shown = cx.view.facts.sticks.listed.get(state.shown);
            if shown.is_some_and(|s| s.id == *stick) {
                for list in [&mut state.inn, &mut state.inn_own] {
                    for n in list.iter_mut().filter(|n| **n == from) {
                        *n = to.clone();
                    }
                }
            }
            // A secret the stick's notice names is named as the stick keeps it now.
            crate::left::renamed(state, stick, &from, &to);
            state.same.forget(stick, &from);
            Logged::Renamed(from, to)
        }
        Err(Unrenamed::Taken) => Logged::RenameTaken(to),
        Err(Unrenamed::SameVault) => Logged::RenameSameVault(to),
        Err(Unrenamed::Failed(why)) => Logged::NotRenamed(from, why),
    };
    state.log.push(line);
    Effects::none()
}

/// The disk process's answer to the Details sheet's hash: only the one it asked last is taken.
pub(crate) fn detailed(
    state: &mut State,
    ticket: faraday_kernel::Ticket,
    sha: Result<Sha256, Failure>,
) -> Fx {
    if !state.hashing.take(ticket) {
        return Effects::none();
    }
    let Some(d) = state.details.as_mut() else {
        return Effects::none();
    };
    match sha {
        Ok(sha) => d.sha = Some(sha),
        Err(why) => d.why = Some(NotHashed(why)),
    }
    Effects::none()
}

/// The Rename popup and the Details sheet go, and an answer awaited is dropped when it comes.
pub(crate) fn close(state: &mut State) {
    state.rename = None;
    state.details = None;
    state.hashing.forget();
    if matches!(state.sheet, Some(Sheet::Rename | Sheet::Details)) {
        state.sheet = None;
    }
}

/// The popup and the sheet go with their file, or with the stick they were opened on.
pub(crate) fn follow(state: &mut State, listed: &[faraday_port::storage::StickInfo]) {
    let gone = state
        .rename
        .as_ref()
        .map(|r| (&r.stick, &r.from))
        .or(state.details.as_ref().map(|d| (&d.stick, &d.name)))
        .is_some_and(|(id, name)| !on_stick(listed, id, name));
    if gone {
        close(state);
    }
}

/// A key while the Rename popup is up: the name's field takes it (its characters at the caret,
/// the caret's moves, Delete and Backspace), Enter renames, Escape closes. With no popup, a key is
/// none of this feature's.
pub(crate) fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) -> Fx {
    if state.sheet != Some(Sheet::Rename) {
        return Effects::none();
    }
    let Some(r) = state.rename.as_mut() else {
        return Effects::none();
    };
    match key {
        Key::Enter => return go(state, cx),
        Key::Escape => close(state),
        key => {
            let _ = faraday_text_field::update(&mut r.stem, faraday_text_field::Msg::Key(key), cx);
        }
    }
    Effects::none()
}
