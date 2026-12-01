//! The read view the owner's `present` maps to a kit model.

use std::borrow::Cow;

use crate::edit::Edit;
use crate::state::State;
use crate::visible::visible;

/// The field, as its owner's `present` reads it.
pub struct Read<'s> {
    state: &'s State,
    now_ms: u64,
}

impl State {
    /// The view at `now_ms`.
    pub fn read(&self, now_ms: u64) -> Read<'_> {
        Read {
            state: self,
            now_ms,
        }
    }
}

impl<'s> Read<'s> {
    /// The text as typed: for a field whose text is no secret, or one whose eye is open.
    pub fn text(&self) -> &'s str {
        self.state.text.as_str()
    }

    /// The text with its hidden characters drawn as marks, one mark for one character.
    pub fn shown(&self) -> Cow<'s, str> {
        visible(self.state.text.as_str())
    }

    /// The characters in view, worked out when the text or the caret last changed: the whole text
    /// when it is short, else [`crate::WINDOW`] characters each side of the caret.
    pub fn window(&self) -> &'s str {
        let w = &self.state.window;
        &self.state.text.as_str()[w.from..w.to]
    }

    /// [`Read::window`] with its hidden characters drawn as marks.
    pub fn shown_window(&self) -> Cow<'s, str> {
        visible(self.window())
    }

    /// The characters of the text before the window.
    pub fn first(&self) -> usize {
        self.state.window.first
    }

    /// The caret and the selection as they stand in the window's characters.
    pub fn window_edit(&self) -> Edit {
        self.state.edit.within(&self.state.window)
    }

    /// The text's length in characters, for the dots of a field drawn as dots.
    pub fn chars(&self) -> usize {
        self.state.window.total
    }

    /// The caret and the selection.
    pub fn edit(&self) -> Edit {
        self.state.edit
    }

    /// The caret shows now; `steady` for a frame that must not blink (a render).
    pub fn caret_on(&self, steady: bool) -> bool {
        self.state.caret_on(self.now_ms, steady)
    }
}
