//! The read view the owner's `present` maps to a kit model.

use std::borrow::Cow;

use crate::edit::Edit;
use crate::state::State;
use crate::visible::visible;

/// The field, as its owner's `present` reads it.
pub struct Read<'s> {
    state: &'s State,
}

impl State {
    /// The view. The caret's blink is the runtime's alone, so the view takes no time.
    pub fn read(&self, _now_ms: u64) -> Read<'_> {
        Read { state: self }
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

    /// The characters in view with the hidden ones drawn as marks, one mark for one character: what
    /// a field draws beside [`Read::window_edit`]'s caret.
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
}
