//! Where the last frame drew the field's characters, for a press, a drag and Up and Down.

use faraday_kernel::Public;

/// Where a line of the field drew its characters: the pixel column of the edge before each
/// character in view, the first of them `first`, and the one after the last. A press or a drag
/// there places the caret.
#[derive(Public, PartialEq, Eq)]
pub struct Line {
    /// The first character in view.
    pub first: usize,
    /// The edges, in pixels.
    pub edges: Vec<i32>,
    /// The pixel rows the line stands in, top and bottom, for a field of several lines; `None`
    /// for one line.
    pub band: Option<(i32, i32)>,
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

    fn end(&self) -> usize {
        self.first + self.edges.len().saturating_sub(1)
    }
}

/// Which of `lines` holds character `i`: the one it falls in, or the one it ends where the next
/// starts later, as the caret is drawn.
fn line_of(lines: &[Line], i: usize) -> Option<usize> {
    lines
        .iter()
        .rposition(|f| f.first <= i && (i < f.end() || f.first == i))
        .or_else(|| lines.iter().rposition(|f| f.first <= i))
}

/// The character index nearest pixel (x, y) in `lines`: on the line under `y`, or the nearest
/// line.
pub(crate) fn index_at(lines: &[Line], (x, y): (i32, i32)) -> Option<usize> {
    let line = lines.iter().min_by_key(|f| {
        let rows = match f.band {
            Some((top, _)) if y < top => top - y,
            Some((_, bottom)) if y >= bottom => y - bottom + 1,
            _ => 0,
        };
        let (l, r) = (
            f.edges.first().copied().unwrap_or(x),
            f.edges.last().copied().unwrap_or(x),
        );
        (rows, (l - x).max(x - r).max(0))
    })?;
    Some(line.index_at(x))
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
