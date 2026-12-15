//! The part's messages and the one place a key or a press changes the field.

use faraday_kernel::{Ctx, Effects, Message, Never, Public};
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::edit::Edit;
use crate::lines::{self, Line};
use crate::rules::Refused;
use crate::state::{Last, State};

/// What a press on this part sends; its owner's `Press` holds it.
#[derive(Public, PartialEq)]
pub enum Press {
    /// The field's box: typing goes to it. Where the caret goes is `Press::At` or `Msg::Placed`.
    Field,
    /// A press on the field landed between this many characters of the text and the rest: the
    /// caret goes there, as the runtime found it from the edges the last frame drew
    /// (`KeyFn::placed`); with Shift held the selection runs from where it was.
    At(usize),
    /// A second press on the field soon after one that placed its caret, landing between this
    /// many characters and the rest: all of the field is selected, or, where all was, the caret
    /// goes there.
    All(usize),
    /// A drag that began in the field is now between this many characters and the rest: the
    /// caret goes there and the selection runs from where the drag began (the press that began it
    /// placed the caret there).
    Drag(usize),
}

impl Press {
    /// The press a press on the field landed as, between `to` characters and the rest: a
    /// `double` press selects all (`KeyFn::placed`'s `Place`).
    #[must_use]
    pub fn placed(to: usize, double: bool, drag: bool) -> Press {
        if drag {
            Press::Drag(to)
        } else if double {
            Press::All(to)
        } else {
            Press::At(to)
        }
    }
}

/// The messages of the text field.
#[derive(Message)]
pub enum Msg {
    /// A press on the part.
    Press(Press),
    /// One key; the character is typed text, so the variant is withheld from the log.
    #[withheld]
    Key(Key),
    /// Shift went down (`true`) or up.
    Shift(bool),
    /// A press on the field released at `at`, the press having gone down at `from`: the caret
    /// goes there; a `double` press soon after selects all of the field, or nothing if all was; a
    /// drag across an edge selects what it went over; with Shift held the selection runs from
    /// where it was.
    Placed {
        /// Where the press began.
        from: (i32, i32),
        /// Where the press ended.
        at: (i32, i32),
        /// Whether it was a double press.
        double: bool,
    },
    /// Where the last frame drew each line of the field.
    Drawn(Vec<Line>),
    /// Replaces the text, with the caret at its end; withheld. A text over the field's cap is not
    /// taken.
    #[withheld]
    Fill(SecretText),
    /// Wipes the text: the screen is left, the entry is given up or done.
    Clear,
    /// Typing goes to the field now: the caret is at the end and nothing is selected.
    Focus,
    /// The first characters of the text, this many, are fixed: the caret, a selection and an
    /// erase stay after them (Vanity's kind's fixed start, `main`'s caret floor).
    Floor(usize),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// A press moves the caret more than this far across, in pixels, or across a character edge by
/// more than the least, and it is a drag.
const DRAG_PX: i32 = 12;
const DRAG_LEAST_PX: i32 = 3;

/// Handles one message and gives the effects.
pub fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Never> {
    match msg {
        // A secret field takes no key and moves no caret with a stick in: what is typed in it
        // stays as it was until the stick is out.
        Msg::Press(_) | Msg::Key(_) | Msg::Placed { .. } | Msg::Focus | Msg::Fill(_)
            if state.rules.secret && cx.view.facts.stick_in() =>
        {
            state.last = Last::Ignored;
        }
        Msg::Press(Press::Field) => {}
        Msg::Press(Press::At(to)) => {
            place_at(state, to);
            state.relayout();
        }
        Msg::Press(Press::Drag(to)) => {
            drag_to(state, to);
            state.relayout();
        }
        Msg::Press(Press::All(to)) => {
            select_all(state, to);
            state.relayout();
        }
        Msg::Key(key) => {
            state.last = key_in(state, key);
            state.relayout();
        }
        Msg::Shift(held) => state.shift = held,
        Msg::Placed { from, at, double } => {
            place(state, from, at, double);
            state.relayout();
        }
        Msg::Drawn(lines) => state.lines = lines,
        Msg::Fill(text) => {
            state.last = Last::Nothing;
            if state.rules.most.is_none_or(|m| text.len() <= m) {
                state.text.set(text.as_str());
                state.edit = Edit::default();
                state.relayout();
            } else {
                state.last = Last::Refused(Refused::TooLong);
            }
        }
        Msg::Clear => state.clear(),
        Msg::Focus => {
            state.edit = Edit::default();
            state.relayout();
        }
        Msg::Floor(fixed) => {
            state.floor = fixed;
            state.edit = state.edit.floored(fixed, state.chars());
            state.relayout();
        }
    }
    Effects::none()
}

/// Applies one key: the caret moves, or the text changes where the caret is or in place of what is
/// selected.
fn key_in(state: &mut State, key: Key) -> Last {
    let n = state.chars();
    let floor = state.floor.min(n);
    let e = state.edit.floored(floor, n);
    let (caret, selected) = (e.caret_in(n), e.selected(n));
    let shift = state.shift;
    // The caret moved to `to`, never before the fixed characters: with Shift the selection grows
    // from where it began.
    let go = |state: &mut State, to: usize, grow: bool| {
        let anchor = if grow { e.anchor.or(Some(caret)) } else { None };
        state.edit = Edit::placed(to.max(floor), anchor, n);
        Last::Moved
    };
    match key {
        Key::Up | Key::Down if state.rules.lines => {
            match lines::line_step(&state.lines, caret, key == Key::Up) {
                Some(to) => go(state, to, shift),
                // On the first line or the last: the key goes on, to scroll as it would.
                None => Last::Ignored,
            }
        }
        Key::Left | Key::Right => {
            let left = key == Key::Left;
            let to = match selected {
                Some((lo, hi)) if !shift => {
                    if left {
                        lo
                    } else {
                        hi
                    }
                }
                _ if left => caret.saturating_sub(1),
                _ => (caret + 1).min(n),
            };
            go(state, to, shift)
        }
        // Home and End let a selection go and put the caret at the field's start or end.
        Key::Home => go(state, floor, shift),
        Key::End => go(state, n, shift),
        Key::Char(c) => match state.rules.takes(c) {
            Ok(Some(c)) => {
                let (lo, hi) = selected.unwrap_or((caret, caret));
                splice(state, (lo, hi), Some(c))
            }
            // A control character is no key of a field.
            Ok(None) => Last::Ignored,
            Err(why) => Last::Refused(why),
        },
        Key::Backspace | Key::Delete => {
            let (lo, hi) = match (selected, key) {
                (Some(r), _) => r,
                (None, Key::Backspace) if caret > floor => (caret - 1, caret),
                (None, Key::Delete) if caret < n => (caret, caret + 1),
                _ => return Last::Ignored,
            };
            splice(state, (lo, hi), None)
        }
        Key::Enter => Last::Enter,
        Key::Escape => Last::Escape,
        Key::Up
        | Key::Down
        | Key::Tab
        | Key::BackTab
        | Key::PageUp
        | Key::PageDown
        | Key::SelectAll
        | Key::Paste
        | Key::Help => Last::Ignored,
    }
}

/// Characters `lo` to `hi` replaced with `insert`. What follows is held in a `SecretText` while
/// the text is cut, which wipes what it drops, and put back. A field that would take less than it
/// was given keeps the original text. The caret is left after what was typed.
fn splice(state: &mut State, (lo, hi): (usize, usize), insert: Option<char>) -> Last {
    let t = state.text.as_str();
    let byte = |i: usize| t.char_indices().nth(i).map_or(t.len(), |(b, _)| b);
    let (blo, bhi) = (byte(lo), byte(hi));
    let grown = blo + insert.map_or(0, char::len_utf8) + (t.len() - bhi);
    if state.rules.most.is_some_and(|m| grown > m) {
        return Last::Refused(Refused::TooLong);
    }
    let tail = SecretText::of(&t[bhi..]);
    state.text.truncate(blo);
    if let Some(c) = insert {
        state.text.push(c);
    }
    state.text.push_str(&tail);
    let at = lo + usize::from(insert.is_some());
    state.edit = Edit::placed(at, None, state.chars());
    Last::Typed
}

/// A press released at `at`: the caret goes there (`main`'s `field_press`).
/// Puts the caret `to` characters in, never before the fixed characters; with Shift held the
/// selection runs from where it was.
fn place_at(state: &mut State, to: usize) {
    let n = state.chars();
    let e = state.edit;
    let anchor = state.shift.then(|| e.anchor.unwrap_or(e.caret_in(n)));
    state.edit = Edit::placed(to.min(n), anchor, n).floored(state.floor, n);
    state.dragged = false;
    state.last = Last::Moved;
}

/// A drag to `to`: the selection runs from where it began, the caret where the drag is.
fn drag_to(state: &mut State, to: usize) {
    let n = state.chars();
    let e = state.edit.floored(state.floor, n);
    let anchor = e.anchor.unwrap_or(e.caret_in(n));
    state.edit = Edit::placed(to.min(n), Some(anchor), n).floored(state.floor, n);
    state.last = Last::Moved;
}

/// A double press: all of the field selected, after its fixed characters; where all was, the
/// caret at `to`.
fn select_all(state: &mut State, to: usize) {
    let n = state.chars();
    let whole = Some((state.floor.min(n), n));
    if n > 0 && state.edit.floored(state.floor, n).selected(n) == whole {
        place_at(state, to);
        return;
    }
    state.edit = Edit {
        caret: None,
        anchor: Some(0),
    }
    .floored(state.floor, n);
    state.dragged = false;
    state.last = Last::Moved;
}

fn place(state: &mut State, from: (i32, i32), at: (i32, i32), double: bool) {
    let n = state.chars();
    let index = |p| lines::index_at(&state.lines, p);
    let dx = (at.0 - from.0).abs();
    let moved = dx + (at.1 - from.1).abs();
    let dragged = dx > DRAG_PX || (moved > DRAG_LEAST_PX && index(at) != index(from));
    let to = index(at).map_or(n, |i| i.min(n));
    let e = state.edit;
    state.edit = if double && !dragged {
        if e.all(n) {
            Edit::placed(to, None, n)
        } else {
            Edit {
                caret: None,
                anchor: Some(0),
            }
        }
    } else {
        let anchor = if dragged {
            Some(index(from).map_or(0, |i| i.min(n)))
        } else if state.shift {
            Some(e.anchor.unwrap_or(e.caret_in(n)))
        } else {
            None
        };
        Edit::placed(to, anchor, n)
    };
    state.edit = state.edit.floored(state.floor, n);
    state.dragged = dragged;
    state.last = Last::Moved;
}
