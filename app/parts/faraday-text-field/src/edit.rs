//! Where the caret and the selection are in a field, in characters from its start.

use faraday_kernel::Public;

/// The caret and the selection. In a field they are not in, the caret is at the end and nothing
/// is selected.
#[derive(Public, Copy, PartialEq, Eq, Default)]
pub struct Edit {
    /// The caret; at the end when `None`.
    pub caret: Option<usize>,
    /// The selection's other end, while something is selected.
    pub anchor: Option<usize>,
}

impl Edit {
    /// The caret in a text `len` characters long.
    pub fn caret_in(&self, len: usize) -> usize {
        self.caret.map_or(len, |c| c.min(len))
    }

    /// The characters selected in a text `len` characters long, from and to, when any are.
    pub fn selected(&self, len: usize) -> Option<(usize, usize)> {
        let a = self.anchor?.min(len);
        let c = self.caret_in(len);
        (a != c).then(|| (a.min(c), a.max(c)))
    }

    /// Whether the whole of a text `len` characters long is selected.
    pub fn all(&self, len: usize) -> bool {
        len > 0 && self.selected(len) == Some((0, len))
    }

    /// The caret and the selection kept at or after `floor`, the fixed characters' end, in a text
    /// `len` long.
    pub(crate) fn floored(self, floor: usize, len: usize) -> Edit {
        let floor = floor.min(len);
        Edit::placed(
            self.caret_in(len).max(floor),
            self.anchor.map(|a| a.min(len).max(floor)),
            len,
        )
    }

    /// The caret at `at` in a text `len` long (the end is `None`), with `anchor` the selection's
    /// other end; an anchor at the caret is no selection.
    pub(crate) fn placed(at: usize, anchor: Option<usize>, len: usize) -> Edit {
        Edit {
            caret: (at < len).then_some(at),
            anchor: anchor.filter(|&a| a != at),
        }
    }
}
