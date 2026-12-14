//! The part's messages and the one place a key or a press changes the field.

use faraday_kernel::{Ctx, Effects, Message, Never, Public};
use faraday_port::event::Key;
use faraday_text::secret::SecretText;
use faraday_text_field::Edit;

use crate::kind::{Kind, Refused};
use crate::state::{Last, State, Which};

/// What a press on this part sends; its owner's `Press` holds it.
#[derive(Public, PartialEq)]
pub enum Press {
    /// The box of a field: typing goes to it. Where its caret goes is `At`, `All` or `Drag`.
    Box(Which),
    /// The eye.
    Eye,
    /// A press on field `which` landed between this many of its characters (or dots) and the
    /// rest: typing goes to it and the caret goes there, as the runtime found it from the edges
    /// the last frame drew (`KeyFn::placed`).
    At(Which, usize),
    /// A second press on field `which` soon after one that placed its caret, landing between this
    /// many characters and the rest: all of it is selected, or, where all was, the caret goes
    /// there.
    All(Which, usize),
    /// A drag that began in field `which` is now between this many characters and the rest: the
    /// caret goes there and the selection runs from where the drag began (the press that began it
    /// placed the caret there).
    Drag(Which, usize),
}

impl Press {
    /// The press a press on field `which` landed as, between `to` characters and the rest: a
    /// `double` press selects all, a `drag` selects from where it began (`KeyFn::placed`'s
    /// `Place`).
    #[must_use]
    pub fn placed(which: Which, to: usize, double: bool, drag: bool) -> Press {
        if drag {
            Press::Drag(which, to)
        } else if double {
            Press::All(which, to)
        } else {
            Press::At(which, to)
        }
    }
}

/// Where a key came from: a hardware key's character makes the step wait for the eye to be
/// opened once, the on-screen keyboard's does not.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum By {
    /// The key came from a hardware keyboard.
    Hardware,
    /// The key came from the on-screen keyboard.
    Screen,
}

impl From<faraday_port::event::KeyBy> for By {
    fn from(by: faraday_port::event::KeyBy) -> By {
        match by {
            faraday_port::event::KeyBy::Hardware => By::Hardware,
            faraday_port::event::KeyBy::Screen => By::Screen,
        }
    }
}

/// The messages of the passphrase field.
#[derive(Message)]
pub enum Msg {
    /// A press on the part.
    Press(Press),
    /// Typing goes to field `which` because the feature moved it there (a field of the form
    /// pressed, the passphrase opened), not because the person pressed in it: the field does not
    /// count it as pressed (MODES §6.1).
    Focus(Which),
    /// One key; the character is a secret, so the variant is withheld from the log.
    #[withheld]
    Key(Key, By),
    /// Sets the passphrase and its repeat: Practice's `faraday` chip, or a passphrase an owner
    /// carries. Withheld: what it holds is a passphrase, never in the log or a replay.
    #[withheld]
    Fill(SecretText),
    /// Sets the passphrase only; withheld.
    #[withheld]
    FillFirst(SecretText),
    /// Sets the repeat only; withheld.
    #[withheld]
    FillAgain(SecretText),
    /// Practice's **Use faraday**, from the host strip (`docs/MODES.md` §6.2): `faraday` in the
    /// field and its repeat where they are empty, drawn plain while it stands as the sample
    /// filled it; anything typed after is masked and the person's. Only in Practice and never on
    /// a field that has no chip (`Read::chip`'s kinds); nothing otherwise.
    UseFaraday,
    /// Wipes both texts, puts typing on the first and closes the eye: the screen is left, a stick
    /// arrived, the entry is given up or done.
    Clear,
    /// The set of passphrase fields drawn changed: the eye closes and nothing waits for it.
    Settled,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// Handles one message and gives the effects.
pub fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Never> {
    let stick = cx.view.facts.stick_in();
    // What the sample filled is masked again by anything but a press or a move of the typing.
    if !matches!(
        msg,
        Msg::Press(_) | Msg::Focus(_) | Msg::Settled | Msg::UseFaraday
    ) {
        state.sampled = false;
    }
    match msg {
        // A field that takes no typing has no press (it is drawn off).
        Msg::Press(_) if stick => {}
        Msg::Press(Press::Box(which)) => {
            state.pressed = true;
            focus(state, which);
        }
        // As a press: a field that takes no typing takes no focus.
        Msg::Focus(_) if stick => {}
        Msg::Focus(which) => focus(state, which),
        Msg::Press(Press::Eye) => state.eye.toggle(),
        // A single field has no repeat to place a caret in.
        Msg::Press(
            Press::At(Which::Again, _) | Press::All(Which::Again, _) | Press::Drag(Which::Again, _),
        ) if state.again.is_none() => {}
        Msg::Press(Press::At(which, to)) => {
            state.pressed = true;
            focus(state, which);
            place_at(state, to);
        }
        Msg::Press(Press::All(which, to)) => {
            state.pressed = true;
            focus(state, which);
            select_all(state, to);
        }
        Msg::Press(Press::Drag(which, to)) => {
            state.pressed = true;
            focus(state, which);
            drag_to(state, to);
        }
        Msg::Key(key, by) => {
            state.last = key_in(state, key, stick);
            // A character went in, by itself or over a selection.
            if by == By::Hardware
                && state.waits_for_eye
                && matches!(key, Key::Char(_))
                && state.last == Last::Typed
            {
                state.eye.typed_by_hardware();
            }
            if state.waits_for_eye && state.bytes() == 0 {
                state.eye.reset();
            }
        }
        Msg::Fill(text) => {
            state.edit = Edit::default();
            state.text.set(text.as_str());
            if let Some(again) = state.again.as_mut() {
                again.set(text.as_str());
            }
        }
        Msg::FillFirst(text) => {
            state.edit = Edit::default();
            state.text.set(text.as_str());
        }
        Msg::FillAgain(text) => {
            state.edit = Edit::default();
            if let Some(again) = state.again.as_mut() {
                again.set(text.as_str());
            }
        }
        Msg::UseFaraday => {
            if cx.view.mode.practice && !matches!(state.kind, Kind::Kdbx | Kind::Item) {
                state.edit = Edit::default();
                if state.text.is_empty() {
                    state.text.set(crate::SAMPLE);
                }
                if let Some(again) = state.again.as_mut()
                    && again.is_empty()
                {
                    again.set(crate::SAMPLE);
                }
                state.sampled = true;
            }
        }
        Msg::Clear => state.clear(),
        Msg::Settled => {
            state.eye.close();
            state.eye.reset();
        }
    }
    Effects::none()
}

/// Typing goes to field `which` (a single field has only the first); the caret goes back to the
/// end where that moved typing, and stays where it was on the field typing already went to.
fn focus(state: &mut State, which: Which) {
    let on_again = which == Which::Again && state.again.is_some();
    if on_again != state.on_again {
        state.edit = Edit::default();
    }
    state.on_again = on_again;
}

/// The characters of the text typing goes to.
fn chars(state: &State) -> usize {
    state.target().as_str().chars().count()
}

/// A press: the caret `to` characters in, nothing selected.
fn place_at(state: &mut State, to: usize) {
    let n = chars(state);
    state.edit = Edit::placed(to.min(n), None, n);
}

/// A drag to `to`: the selection runs from where it began, the caret where the drag is.
fn drag_to(state: &mut State, to: usize) {
    let n = chars(state);
    let e = state.edit;
    let anchor = e.anchor.map_or(e.caret_in(n), |a| a.min(n));
    state.edit = Edit::placed(to.min(n), Some(anchor), n);
}

/// A double press: all of the field selected; where all was, the caret at `to`.
fn select_all(state: &mut State, to: usize) {
    let n = chars(state);
    if state.edit.all(n) {
        place_at(state, to);
    } else {
        state.edit = Edit::placed(n, Some(0), n);
    }
}

/// Applies one key. The stick rule comes first: with a stick in the way no character, Backspace,
/// Delete, Enter, Tab or Shift-Tab goes in, and Left, Right, Home, End and select all move
/// nothing. Then the caret's keys, the kind's characters and most, Backspace and Delete at the
/// caret or over the selection, and Tab between a pair. Enter and Escape are for the screen.
fn key_in(state: &mut State, key: Key, stick: bool) -> Last {
    if stick
        && matches!(
            key,
            Key::Char(_) | Key::Backspace | Key::Delete | Key::Enter | Key::Tab | Key::BackTab
        )
    {
        return Last::Refused(Refused::Stick);
    }
    if stick
        && matches!(
            key,
            Key::Left | Key::Right | Key::Home | Key::End | Key::SelectAll
        )
    {
        return Last::Ignored;
    }
    let n = chars(state);
    let e = state.edit;
    let (caret, selected) = (e.caret_in(n), e.selected(n));
    // The caret to `to`, and the selection let go.
    let go = |state: &mut State, to: usize| {
        state.edit = Edit::placed(to, None, n);
        Last::Moved
    };
    match key {
        Key::Left => go(
            state,
            selected.map_or(caret.saturating_sub(1), |(lo, _)| lo),
        ),
        Key::Right => go(state, selected.map_or((caret + 1).min(n), |(_, hi)| hi)),
        Key::Home => go(state, 0),
        Key::End => go(state, n),
        Key::SelectAll if n == 0 => Last::Ignored,
        Key::SelectAll => {
            state.edit = Edit::placed(n, Some(0), n);
            Last::Moved
        }
        // A control character is no key of a field.
        // (A vault item's field takes a line break: a note, an entry's notes.)
        Key::Char(c) if c.is_control() && !(c == '\n' && state.kind == Kind::Item) => Last::Ignored,
        Key::Char(c) if !state.kind.takes(c) => Last::Refused(Refused::Ascii),
        Key::Char(c) => splice(state, selected.unwrap_or((caret, caret)), Some(c)),
        Key::Backspace | Key::Delete => {
            let (lo, hi) = match (selected, key) {
                (Some(r), _) => r,
                (None, Key::Backspace) if caret > 0 => (caret - 1, caret),
                (None, Key::Delete) if caret < n => (caret, caret + 1),
                _ => return Last::Ignored,
            };
            splice(state, (lo, hi), None)
        }
        Key::Tab | Key::BackTab if state.again.is_some() => {
            state.on_again = !state.on_again;
            state.edit = Edit::default();
            Last::Typed
        }
        Key::Enter => Last::Enter,
        Key::Escape => Last::Escape,
        _ => Last::Ignored,
    }
}

/// Characters `lo` to `hi` of the text typing goes to replaced with `insert`. What follows is held
/// in a `SecretText` while the text is cut, which wipes what it drops, and put back: no plain copy
/// of any of it is made. A character that would take the text past the kind's most is refused and
/// the text kept as it was. The caret is left after what was typed.
fn splice(state: &mut State, (lo, hi): (usize, usize), insert: Option<char>) -> Last {
    let most = state.kind.most();
    let t = target(state);
    let s = t.as_str();
    let byte = |i: usize| s.char_indices().nth(i).map_or(s.len(), |(b, _)| b);
    let (blo, bhi) = (byte(lo), byte(hi));
    let grown = blo + insert.map_or(0, char::len_utf8) + (s.len() - bhi);
    if insert.is_some() && most.is_some_and(|m| grown > m) {
        return Last::Refused(Refused::TooLong);
    }
    let tail = SecretText::of(&s[bhi..]);
    t.truncate(blo);
    if let Some(c) = insert {
        t.push(c);
    }
    t.push_str(&tail);
    let n = t.as_str().chars().count();
    state.edit = Edit::placed(lo + usize::from(insert.is_some()), None, n);
    Last::Typed
}

/// The text typing goes to.
fn target(state: &mut State) -> &mut SecretText {
    match (state.on_again, state.again.as_mut()) {
        (true, Some(again)) => again,
        _ => &mut state.text,
    }
}
