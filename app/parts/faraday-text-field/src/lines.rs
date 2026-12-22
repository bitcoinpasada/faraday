//! Where the last frame drew the field's characters, for Up and Down.

use faraday_kernel::Public;

/// Where a line of the field drew its characters: the pixel column of the edge before each
/// character in view, the first of them `first`, and the one after the last.
#[derive(Public, PartialEq, Eq)]
pub struct Line {
    /// The first character in view.
    pub first: usize,
    /// The edges, in pixels.
    pub edges: Vec<i32>,
}

impl Line {
    /// The place between characters nearest pixel column `x`.
    pub fn index_at(&self, x: i32) -> usize {
        let j = self
            .edges
            .iter()
            .enumerate()
            .min_by_key(|(_, e)| (**e - x).abs())
            .map_or(0, |(j, _)| j);
        self.first + j
    }
}

/// Which of `lines` holds character `i`: the last that starts at or before it, as the caret is
/// drawn.
fn line_of(lines: &[Line], i: usize) -> Option<usize> {
    lines.iter().rposition(|f| f.first <= i)
}

/// The character index on the line above (`up`) or below the one character `i` is on, nearest its
/// column: `None` on the first or last line, or a field of one.
pub(crate) fn line_step(lines: &[Line], i: usize, up: bool) -> Option<usize> {
    let at = line_of(lines, i)?;
    let f = &lines[at];
    let x = *f.edges.get(i - f.first).or(f.edges.last())?;
    let to = if up { at.checked_sub(1)? } else { at + 1 };
    Some(lines.get(to)?.index_at(x))
}
