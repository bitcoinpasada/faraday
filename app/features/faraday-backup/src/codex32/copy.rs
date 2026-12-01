//! A string's Codex32QR drawn by hand (`docs/CODEX32.md` §9.5, §10.1): which squares the blank
//! sheet already prints, so the person draws only the rest.

/// The side of a Codex32QR in squares: version 3 (`docs/CODEX32.md` §10.1).
pub(crate) const QR_SIDE: usize = 29;

/// Whether square (x, y) of a Codex32QR is printed dark on the Starter's Codex32QR sheet
/// (`docs/CODEX32.md` §11): the patterns every version 3 code shares, which are the three
/// finders, the timing lines between them, the alignment square and the dark module. Not the
/// separators, which are light, nor the format areas, which depend on the code's mask. The copy
/// grid draws these grey, as printed already.
pub(crate) fn printed(x: usize, y: usize) -> bool {
    let n = QR_SIDE;
    if x >= n || y >= n {
        return false;
    }
    if x == 8 && y == n - 8 {
        return true;
    }
    // A finder at (ox, oy): a dark ring, a light ring, a dark 3 x 3.
    for (ox, oy) in [(0, 0), (n - 7, 0), (0, n - 7)] {
        if (ox..ox + 7).contains(&x) && (oy..oy + 7).contains(&y) {
            let (dx, dy) = (x - ox, y - oy);
            let ring = dx == 0 || dx == 6 || dy == 0 || dy == 6;
            let core = (2..=4).contains(&dx) && (2..=4).contains(&dy);
            return ring || core;
        }
    }
    // The timing lines run between the finders, dark on even squares.
    if y == 6 && (8..n - 8).contains(&x) {
        return x.is_multiple_of(2);
    }
    if x == 6 && (8..n - 8).contains(&y) {
        return y.is_multiple_of(2);
    }
    // The alignment square, centred on (n - 7, n - 7).
    let (dx, dy) = (x.abs_diff(n - 7), y.abs_diff(n - 7));
    dx <= 2 && dy <= 2 && (dx == 2 || dy == 2 || (dx == 0 && dy == 0))
}
