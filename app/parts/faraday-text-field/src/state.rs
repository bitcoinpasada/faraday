//! The field's state: its text, its rules, the caret and the selection.

use core::fmt;

use faraday_kernel::{AtLock, Holds, Public};
use faraday_text::secret::SecretText;

use crate::edit::Edit;
use crate::lines::Line;
use crate::rules::{Refused, Rules};
use crate::window::Window;

/// What the last key or press did to the field (`main`'s `edit_key` answer): the owner reads it
/// after routing, since a part tells its owner nothing by an out.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Last {
    /// Nothing yet, or a fill or a clear since.
    Nothing,
    /// The text changed.
    Typed,
    /// The caret or the selection moved.
    Moved,
    /// The key was refused, and why.
    Refused(Refused),
    /// Enter: the screen decides what it means.
    Enter,
    /// Escape: the screen decides what it means.
    Escape,
    /// Not a key of the field (a control character, a paste, Up on a first line): the owner may
    /// use it, as scrolling.
    Ignored,
}

/// One text field. It holds no plain text and has no `Clone` and no `PartialEq`; its `Debug`
/// names a length only.
pub struct State {
    pub(crate) rules: Rules,
    /// The characters at the text's start that are fixed (Vanity's `bc1q`): the caret, a
    /// selection and an erase stay after them.
    pub(crate) floor: usize,
    pub(crate) text: SecretText,
    pub(crate) edit: Edit,
    /// What is in view, worked out when the text or the caret changes.
    pub(crate) window: Window,
    pub(crate) shift: bool,
    /// Where the last frame drew each line of the field's characters.
    pub(crate) lines: Vec<Line>,
    /// The tick the caret's blink last started over at: a key or a press.
    pub(crate) caret_at: u64,
    /// The last frame drew a caret, and whether it showed.
    pub(crate) caret_drawn: Option<bool>,
    /// The last press was a drag.
    pub(crate) dragged: bool,
    pub(crate) last: Last,
}

impl State {
    /// An empty field of `rules`.
    pub fn new(rules: Rules) -> State {
        State {
            rules,
            floor: 0,
            text: SecretText::new(),
            edit: Edit::default(),
            window: Window::default(),
            shift: false,
            lines: Vec::new(),
            caret_at: 0,
            caret_drawn: None,
            dragged: false,
            last: Last::Nothing,
        }
    }

    /// What the last key or press did.
    pub fn last(&self) -> Last {
        self.last
    }

    /// The text, for the call that takes it.
    pub fn secret(&self) -> &SecretText {
        &self.text
    }

    /// The text is empty.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The field's text's length in characters.
    pub fn chars(&self) -> usize {
        self.text.chars().count()
    }

    /// The caret and the selection.
    pub fn edit(&self) -> Edit {
        self.edit
    }

    /// Whether Shift is held.
    pub fn shift(&self) -> bool {
        self.shift
    }

    /// Whether the last press was a drag (`main`'s `field_press` answer).
    pub fn dragged(&self) -> bool {
        self.dragged
    }

    /// Whether the last frame's caret differs from what it is at `now_ms`: the frame-only redraw
    /// plan (`main`'s `caret_changed`).
    pub fn caret_changed(&self, now_ms: u64, steady: bool) -> bool {
        self.caret_drawn
            .is_some_and(|on| on != self.caret_on(now_ms, steady))
    }

    /// Whether the caret shows at `now_ms`: it blinks, on for a half period and off for one,
    /// starting on at the last key or press.
    pub fn caret_on(&self, now_ms: u64, steady: bool) -> bool {
        steady || (now_ms.saturating_sub(self.caret_at) / CARET_HALF_MS).is_multiple_of(2)
    }

    /// Wipes the text and puts the caret at the end.
    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.edit = Edit::default();
        self.window = Window::default();
        self.shift = false;
        self.lines.clear();
        self.caret_drawn = None;
        self.dragged = false;
        self.last = Last::Nothing;
    }
}

/// The caret's half period, in milliseconds.
pub(crate) const CARET_HALF_MS: u64 = 530;

/// Length only, never the text.
impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "text_field::State({} bytes)", self.text.len())
    }
}

impl AtLock for State {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: !self.text.is_empty(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// What was typed stays; a field shows no secret of its own to take off the screen.
    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.clear();
    }
}
