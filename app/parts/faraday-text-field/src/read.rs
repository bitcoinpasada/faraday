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

    /// The text's length in characters, for the dots of a field drawn as dots.
    pub fn chars(&self) -> usize {
        self.state.chars()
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
