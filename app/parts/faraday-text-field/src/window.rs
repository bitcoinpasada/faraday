//! The part of the text in view, worked out when the text or the caret changes and kept in the
//! field's state: drawing only reads it (`docs/SPEED.md` §3.3).

use crate::edit::Edit;
use crate::state::State;

/// The most characters in view on each side of the caret. A text of up to twice this is in view
/// whole. Wide enough for any row the field is drawn in, and small enough that a text of a
/// megabyte costs a frame what a short one does.
pub const WINDOW: usize = 256;

/// Which characters of the text are in view: character and byte offsets only, never a copy of
/// the text.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Window {
    /// Characters before the window.
    pub(crate) first: usize,
    /// The window's bytes in the text.
    pub(crate) from: usize,
    pub(crate) to: usize,
    /// The window's length in characters, and the text's.
    pub(crate) len: usize,
    pub(crate) total: usize,
}

impl State {
    /// Works the window out again from the text and the caret: the whole text when it is short,
    /// else [`WINDOW`] characters each side of the caret. Called by each change of the text or the
    /// caret, never while drawing.
    pub(crate) fn relayout(&mut self) {
        let text = self.text.as_str();
        let n = text.chars().count();
        let (lo, hi) = if n <= 2 * WINDOW {
            (0, n)
        } else {
            let caret = self.edit.caret_in(n);
            (caret.saturating_sub(WINDOW), (caret + WINDOW).min(n))
        };
        let (from, to) = if (lo, hi) == (0, n) {
            (0, text.len())
        } else {
            let mut at = text.char_indices().map(|(i, _)| i).chain([text.len()]);
            let from = at.nth(lo).unwrap_or(text.len());
            let to = at.nth(hi - lo - 1).unwrap_or(text.len());
            (from, to)
        };
        self.window = Window {
            first: lo,
            from,
            to,
            len: hi - lo,
            total: n,
        };
    }
}

impl Edit {
    /// The caret and the selection as they stand in `window`'s characters: a caret or an anchor
    /// outside it is at its nearer end.
    pub(crate) fn within(&self, w: &Window) -> Edit {
        let rel = |i: usize| i.saturating_sub(w.first).min(w.len);
        let caret = self.caret_in(w.total);
        Edit::placed(rel(caret), self.anchor.map(|a| rel(a.min(w.total))), w.len)
    }
}
