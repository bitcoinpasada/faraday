//! The stick's own name, its FAT label (`docs/STICK-IDENTITY.md` §6; `docs/FLOWS.md`, Files, Rename
//! stick): the popup, the label it makes, the disk process asked for the stick the popup was
//! opened on, and the visit's line saying what was written.

use faraday_boot::layout::is_boot_label;
use faraday_fat::{BadName, Error};
use faraday_kernel::{Ctx, Effects, Underway};
use faraday_port::event::Key;
use faraday_port::storage::{Name, NameRefused};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::arrive::Fx;
use crate::state::{Naming, Sheet};
use crate::{Logged, Msg, State};

/// What the popup's line under the field says of what is typed.
pub(crate) enum Label {
    /// The label as FAT keeps it: capitals, the spaces at the ends dropped; empty for no name.
    Written(Text),
    /// Why it is not used.
    Refused(&'static str),
}

/// The label `typed` makes, or why not.
pub(crate) fn checked(s: &Strings, typed: &str) -> Label {
    match faraday_fat::label_bytes(typed) {
        Err(Error::Name(BadName::Long)) => Label::Refused(s.stick_name_long),
        Err(_) => Label::Refused(s.stick_name_character),
        Ok(None) => Label::Written(Text::new()),
        Ok(Some(b)) if is_boot_label(&b) => Label::Refused(s.stick_name_boot),
        Ok(Some(b)) => Label::Written(Text::of(String::from_utf8_lossy(&b).trim_end_matches(' '))),
    }
}

/// The Rename stick button: the popup opens on the stick shown, holding its label.
pub(crate) fn open(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let listed = &cx.view.facts.sticks.listed;
    if let Some(stick) = listed.get(state.shown.min(listed.len().saturating_sub(1))) {
        state.naming = Some(Naming {
            stick: stick.id.clone(),
            typed: stick.label.clone(),
            underway: Underway,
        });
        state.sheet = Some(Sheet::StickName);
    }
    Effects::none()
}

/// The popup's Rename: a label FAT can hold asks the disk process, while the stick the popup was
/// opened on is still listed; a refused one does nothing and the popup stays.
pub(crate) fn go(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let Some(n) = state.naming.as_ref() else {
        return Effects::none();
    };
    let Label::Written(label) = checked(&faraday_strings::EN, n.typed.as_str()) else {
        return Effects::none();
    };
    let Some(n) = state.naming.take() else {
        return Effects::none();
    };
    if state.sheet == Some(Sheet::StickName) {
        state.sheet = None;
    }
    if !cx.view.facts.sticks.listed.iter().any(|s| s.id == n.stick) {
        return Effects::none();
    }
    Effects::none().ask(
        Name {
            stick: n.stick.clone(),
            label: label.clone(),
        },
        (n.stick, label),
        |(stick, label), done| Msg::Named { stick, label, done },
    )
}

/// The disk process's answer: the visit's line says what was written or why not.
pub(crate) fn named(state: &mut State, label: Text, done: Result<(), NameRefused>) -> Fx {
    state.log.push(match done {
        Ok(()) if label.is_empty() => Logged::StickUnnamed,
        Ok(()) => Logged::StickNamed(label),
        Err(NameRefused::Invalid) => Logged::StickNameInvalid,
        Err(NameRefused::Failed(why)) => Logged::StickNotNamed(why),
    });
    Effects::none()
}

/// The popup goes.
pub(crate) fn close(state: &mut State) {
    state.naming = None;
    if state.sheet == Some(Sheet::StickName) {
        state.sheet = None;
    }
}

/// The popup goes with the stick it was opened on.
pub(crate) fn follow(state: &mut State, listed: &[faraday_port::storage::StickInfo]) {
    let gone = state
        .naming
        .as_ref()
        .is_some_and(|n| !listed.iter().any(|s| s.id == n.stick));
    if gone {
        close(state);
    }
}

/// A key while the popup is up: its characters go into the label, Enter renames, Escape closes.
pub(crate) fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) -> Fx {
    let Some(n) = state.naming.as_mut() else {
        return Effects::none();
    };
    match key {
        Key::Enter => return go(state, cx),
        Key::Escape => close(state),
        Key::Char(c) => n.typed.push(c),
        Key::Backspace => {
            n.typed.pop();
        }
        Key::Delete
        | Key::Up
        | Key::Down
        | Key::Left
        | Key::Right
        | Key::Tab
        | Key::BackTab
        | Key::Home
        | Key::End
        | Key::PageUp
        | Key::PageDown
        | Key::SelectAll
        | Key::Paste
        | Key::Help => {}
    }
    Effects::none()
}
