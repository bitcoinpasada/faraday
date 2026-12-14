//! The worksheet organism (09 §3.3): a codex32 checksum worksheet drawn as the booklet draws it,
//! cell for cell. The first row is boxes 1 to 16 (`MS1` and the first 13 characters), bolded and
//! numbered; under it `+` and the residue of `ms`; then, a step at a time, an `=` row (the sum,
//! its leading cells lettered a, b, c, … in their bottom left corners, and the next characters
//! of the string brought down at its end, bolded and numbered) and a `+` row (the checksum
//! table's row the leading cells select); last, `=` and the final row, which reads
//! `SECRETSHARE32`. Columns are the string's boxes, in groups of four; rows go in pairs; the
//! `=` rows' cells in the checksum's columns are on the checksum container.
//!
//! Where the model gives a fitted cell the whole sheet is drawn at it and the page follows the
//! work; else it is drawn in a view no taller than the class's and as wide as its column, and pans
//! (the region's scroll down, the model's `pan_x` across). Only the cells in the view are drawn.
//! Drawing only: every value is read from the model's closures, and nothing here computes but
//! the cells' places.

use faraday_atoms::hits::Shape;
use faraday_atoms::region::{Extent, Region};
use faraday_atoms::ui::W;
use faraday_atoms::{Anchor, Pressed, Ui};
use faraday_tokens::dims::{
    self, CODEX32_CELL_CHAR_PART, CODEX32_CELL_FIT_MAX, CODEX32_CELL_FIT_MIN,
    CODEX32_CELL_FIT_STEP, CODEX32_CELL_NOTE, CODEX32_CELL_NOTE_INSET, CODEX32_CELL_NOTE_RISE,
    CODEX32_FRONT_STROKE, CODEX32_MARK_GAP, CODEX32_SHEET_BOLD, CODEX32_SHEET_GAP,
};
use faraday_tokens::palette::{Paint, Role};

/// Boxes 1 to 3 of every string, as the booklet prints them.
const PREFIX: &[u8] = b"MS1";

/// What a masked character is drawn as.
pub(crate) const MASK: &str = "\u{2022}";

/// What drawing reads of a checksum worksheet: its shape, and its cells through the closures the
/// owner of the worksheet lends (each holds a borrow of it), never copied.
pub struct Paper<'a> {
    /// Characters in the string, `ms1` included.
    pub chars: usize,
    /// Characters of checksum: 13, or 15 at 127 characters.
    pub len: usize,
    /// Steps of the ladder.
    pub steps: usize,
    /// The last box before the checksum.
    pub last_data: usize,
    /// The residue of `ms`.
    pub hrp: &'static [u8],
    /// What the final row must read.
    pub target: &'static [u8],
    /// The box of sum row `j`'s first cell.
    pub sum_box: Box<dyn Fn(usize) -> usize + 'a>,
    /// Characters step `j` takes.
    pub width: Box<dyn Fn(usize) -> usize + 'a>,
    /// The character given at box `b`.
    pub symbol: Box<dyn Fn(usize) -> Option<u8> + 'a>,
    /// Cell `i` of sum row `j` (row `steps`: the final row).
    pub sum: Box<dyn Fn(usize, usize) -> Option<u8> + 'a>,
    /// Cell `i` of lookup row `j`.
    pub lookup: Box<dyn Fn(usize, usize) -> Option<u8> + 'a>,
}

impl Paper<'_> {
    fn lookup_box(&self, j: usize) -> usize {
        (self.sum_box)(j) + (self.width)(j)
    }
}

/// A cell a press can open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The string's own character at box `b`.
    Given(u8),
    /// Cell `i` of the residue of `ms`.
    Hrp(u8),
    /// Cell `i` of sum row `j`.
    Sum(u8, u8),
    /// Cell `i` of lookup row `j`.
    Lookup(u8, u8),
}

/// The model.
pub struct WorksheetModel<'s, A> {
    /// The sheet.
    pub paper: Paper<'s>,
    /// The region of the sheet's view, which keeps its scroll down.
    pub region: Anchor,
    /// A value 0 to 31 as the character the booklet writes.
    pub char_of: fn(u8) -> char,
    /// The cell where the whole sheet fits the room, or none: then it is drawn in a view.
    pub fit: Option<f32>,
    /// The tallest the view is, where the room gives less than the class does.
    pub cap: Option<f32>,
    /// Fit the whole sheet to the room where one cell of the fitted sizes does, on a window with
    /// more than one column; else it pans in its view.
    pub whole: bool,
    /// The view follows the front box across: when the front box changes, panned as far as
    /// brings it in, from where the person left it; a person who pans away after stays there.
    pub follow: bool,
    /// The box being filled, outlined in the accent.
    pub front: Option<usize>,
    /// Characters are drawn as dots.
    pub hide: bool,
    /// Only the final row (Check a string's first look).
    pub only_final: bool,
    /// The sheet's number, for the cells' presses.
    pub sheet: u8,
    /// What a press on a cell sends, where a press opens its working.
    pub press: Option<fn(u8, Spot) -> A>,
}

/// Where a checksum worksheet's cells are, by the cell's side: pure arithmetic on box and row
/// numbers.
#[derive(Clone, Copy)]
struct Geom {
    /// A cell's side.
    cell: f32,
    /// The gap between groups of four columns and between pairs of rows.
    gap: f32,
    /// Room round the sheet for the front cell's outline.
    pad: f32,
}

impl Geom {
    fn at(cell: f32) -> Geom {
        Geom {
            cell,
            gap: CODEX32_SHEET_GAP,
            pad: CODEX32_FRONT_STROKE,
        }
    }

    /// The left edge of box `b`'s column.
    fn col(&self, b: usize) -> f32 {
        let i = b.saturating_sub(1);
        self.pad + i as f32 * self.cell + (i / 4) as f32 * self.gap
    }

    /// The top of row `r` (0 the first row).
    fn row(&self, r: usize) -> f32 {
        self.pad + r as f32 * self.cell + (r / 2) as f32 * self.gap
    }

    /// The whole sheet's size: across and down.
    fn size(&self, p: &Paper<'_>) -> (f32, f32) {
        (
            self.col(p.chars) + self.cell + self.pad,
            self.row(final_row(p)) + self.cell + self.pad,
        )
    }

    /// Where box `b` stands as a given (bolded) cell: its left, top and side.
    fn box_spot(&self, p: &Paper<'_>, b: usize) -> Option<(f32, f32, f32)> {
        let r = given_row(p, b)?;
        Some((self.col(b), self.row(r), self.cell))
    }
}

/// The largest whole cell from `CODEX32_CELL_FIT_MIN` to `CODEX32_CELL_FIT_MAX` at which the
/// whole sheet fits `room` (wide, tall, units), or none where it does not fit at the least.
pub fn fit_cell(p: &Paper<'_>, room: (f32, f32)) -> Option<f32> {
    let mut cell = CODEX32_CELL_FIT_MAX;
    while cell >= CODEX32_CELL_FIT_MIN {
        let (w, h) = Geom::at(cell).size(p);
        if w <= room.0 && h <= room.1 {
            return Some(cell);
        }
        cell -= CODEX32_CELL_FIT_STEP;
    }
    None
}

/// The final row's number: after the first row, the residue's row and a pair of rows per step.
fn final_row(p: &Paper<'_>) -> usize {
    2 + 2 * p.steps
}

/// The last box of the first row: `MS1` and the first row of data.
fn head_last(p: &Paper<'_>) -> usize {
    3 + p.len
}

/// The row box `b` is given in: 0 for the first row, else the `=` row of the step that brings it
/// down.
fn given_row(p: &Paper<'_>, b: usize) -> Option<usize> {
    if b == 0 || b > p.chars {
        return None;
    }
    if b <= head_last(p) {
        return Some(0);
    }
    (0..p.steps)
        .find(|&j| {
            let from = (p.sum_box)(j) + p.len;
            (from..from + (p.width)(j)).contains(&b)
        })
        .map(|j| 2 + 2 * j)
}

/// The letter of a leading cell, counted from 0: a to z, then aa, ab, …, as the booklet letters
/// them.
pub fn letter(n: usize) -> String {
    let mut n = n + 1;
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(b'a' + (n % 26) as u8);
        n /= 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// One cell as drawn.
pub(crate) struct Drawn {
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// What it reads, and its colour.
    pub(crate) text: Option<(String, Paint)>,
    /// Bolded: the string's own characters.
    pub(crate) bold: bool,
    /// In the checksum's columns of an `=` row.
    pub(crate) pink: bool,
    /// Its box number, top right (the bolded cells).
    pub(crate) number: Option<usize>,
    /// Its letter, bottom left (an `=` row's leading cells).
    pub(crate) letter: Option<String>,
    /// A final-row cell that differs from what the row must read.
    pub(crate) differs: bool,
    /// What a press on it opens.
    pub(crate) spot: Option<Spot>,
}

struct Lay<'a, 'b, A> {
    m: &'a WorksheetModel<'b, A>,
    g: &'a Geom,
    out: Vec<Drawn>,
    /// Each row's first cell's place and its mark (`+` or `=`).
    marks: Vec<(f32, f32, &'static str)>,
}

impl<A> Lay<'_, '_, A> {
    fn upper(&self, v: u8) -> String {
        (self.m.char_of)(v).to_ascii_uppercase().to_string()
    }

    /// A character as drawn: a capital, or a dot under the mask.
    fn shown(&self, v: Option<u8>) -> Option<(String, Paint)> {
        v.map(|v| {
            let t = if self.m.hide {
                MASK.to_string()
            } else {
                self.upper(v)
            };
            (t, Role::OnSurface.paint())
        })
    }

    /// Box `b` of the string, bolded and numbered, in row `r`.
    fn given(&mut self, b: usize, r: usize, pink: bool) {
        let p = &self.m.paper;
        let text = if b <= 3 {
            Some((
                char::from(PREFIX[b - 1]).to_string(),
                Role::OnSurface.paint(),
            ))
        } else {
            self.shown((p.symbol)(b))
        };
        let spot = (b >= 4 && (p.symbol)(b).is_some()).then_some(Spot::Given(b as u8));
        self.out.push(Drawn {
            x: self.g.col(b),
            y: self.g.row(r),
            text,
            bold: true,
            pink,
            number: Some(b),
            letter: None,
            differs: false,
            spot,
        });
    }

    /// A worked cell in box `b`'s column of row `r`, reading `v`.
    fn plain(&mut self, b: usize, r: usize, v: Option<u8>, spot: Spot) -> &mut Drawn {
        let text = self.shown(v);
        self.out.push(Drawn {
            x: self.g.col(b),
            y: self.g.row(r),
            text,
            bold: false,
            pink: false,
            number: None,
            letter: None,
            differs: false,
            spot: v.is_some().then_some(spot),
        });
        let n = self.out.len() - 1;
        &mut self.out[n]
    }

    fn mark(&mut self, b: usize, r: usize, m: &'static str) {
        self.marks.push((self.g.col(b), self.g.row(r), m));
    }

    /// The first row and the residue of `ms` under it.
    fn head(&mut self) {
        let p = &self.m.paper;
        for b in 1..=head_last(p) {
            self.given(b, 0, false);
        }
        self.mark(4, 1, "+");
        for (i, &v) in p.hrp.iter().enumerate() {
            self.plain(4 + i, 1, Some(v), Spot::Hrp(i as u8));
        }
    }

    /// Step `j`: its `=` row, the leading cells lettered from `lettered` and the characters it
    /// brings down at its end, and its `+` row.
    fn step(&mut self, j: usize, lettered: usize) {
        let p = &self.m.paper;
        let (len, last_data) = (p.len, p.last_data);
        let (r, start) = (2 + 2 * j, (p.sum_box)(j));
        let width = (p.width)(j);
        self.mark(start, r, "=");
        for i in 0..len {
            let d = self.plain(start + i, r, (p.sum)(j, i), Spot::Sum(j as u8, i as u8));
            d.pink = start + i > last_data;
            if i < width {
                d.letter = Some(letter(lettered + i));
            }
        }
        for b in start + len..start + len + width {
            self.given(b, r, b > last_data);
        }
        let (r, start) = (r + 1, p.lookup_box(j));
        self.mark(start, r, "+");
        for i in 0..len {
            self.plain(
                start + i,
                r,
                (p.lookup)(j, i),
                Spot::Lookup(j as u8, i as u8),
            );
        }
    }

    /// The final row, in row `r`: what it reads, worked out, or, until it is, what it must read,
    /// faint, as the booklet's verification sheet prints it.
    fn last(&mut self, r: usize) {
        let p = &self.m.paper;
        let (fin, start) = (p.steps, (p.sum_box)(p.steps));
        self.mark(start, r, "=");
        for (i, &want) in p.target.iter().enumerate() {
            let v = (p.sum)(fin, i);
            let wanted = self.upper(want);
            let shown = v.map(|v| self.upper(v));
            let d = self.plain(start + i, r, v, Spot::Sum(fin as u8, i as u8));
            d.differs = v.is_some_and(|v| v != want);
            d.text = match (v, shown) {
                (Some(_), Some(s)) if d.differs => Some((s, Role::Error.paint())),
                (Some(_), _) => d.text.take(),
                _ => Some((wanted, Role::OnSurfaceVariant.paint())),
            };
        }
    }
}

/// Every cell of the sheet, in rows; with each row's first cell's place and its mark.
fn cells<A>(m: &WorksheetModel<'_, A>, g: &Geom) -> (Vec<Drawn>, Vec<(f32, f32, &'static str)>) {
    let mut lay = Lay {
        m,
        g,
        out: Vec::new(),
        marks: Vec::new(),
    };
    if m.only_final {
        lay.last(0);
    } else {
        lay.head();
        let mut lettered = 0;
        for j in 0..m.paper.steps {
            lay.step(j, lettered);
            lettered += (m.paper.width)(j);
        }
        lay.last(final_row(&m.paper));
    }
    (lay.out, lay.marks)
}

/// Draws the sheet at (x, y), `w` wide: whole at the fitted cell where there is one, else panned
/// in a view. Returns the height drawn.
pub fn draw<A: Pressed>(
    m: &WorksheetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let p = &m.paper;
    let class = ui.class();
    // The final row alone is always in its view.
    let fitted = m.fit.or_else(|| {
        let room = (w, m.cap.unwrap_or_else(|| dims::codex32_sheet_view(class)));
        (m.whole && !ui.compact)
            .then(|| fit_cell(p, room))
            .flatten()
    });
    let fit = fitted.filter(|_| !m.only_final);
    let g = Geom::at(fit.unwrap_or_else(|| dims::codex32_cell(class)));
    let (cw, ch) = if m.only_final {
        // The final row alone, from the column left of its first cell, where its `=` stands.
        (g.size(p).0, g.cell + 2.0 * g.pad)
    } else {
        g.size(p)
    };
    // Shifted so the final row alone starts at the view's left.
    let sx = if m.only_final {
        g.col((p.sum_box)(p.steps) - 1) - g.pad
    } else {
        0.0
    };
    // Whole, the view is the sheet: nothing pans.
    let (vw, vh) = if fit.is_some() {
        (w.min(cw), ch)
    } else {
        (
            w,
            ch.min(m.cap.unwrap_or_else(|| dims::codex32_sheet_view(class))),
        )
    };
    let max = ((cw - sx - vw).max(0.0), (ch - vh).max(0.0));
    // Panned by the person (the region's entries, the runtime's wheel, finger and keys); the
    // front box is brought in when it changes, not held there: the least move that shows it, in a
    // timed move (`faraday_atoms::follow`).
    if let (true, Some(front), None) = (m.follow, m.front, fit)
        && let Some((left, top, side)) = g.box_spot(p, front)
    {
        let key = u32::try_from(front).map_or(0, |b| b.saturating_add(1));
        ui.follow_view(m.region, key, |(px, py)| {
            // The front box's side stays in the view, a cell of margin round it where it fits.
            let least = |at: f32, from: f32, view: f32| {
                let margin = ((view - side) / 2.0).max(0.0).min(g.cell);
                if from - margin < at {
                    from - margin
                } else if from + side + margin > at + view {
                    (from + side + margin - view).min(from - margin)
                } else {
                    at
                }
            };
            (
                least(px, left - sx, vw).clamp(0.0, max.0),
                least(py, top, vh).clamp(0.0, max.1),
            )
        });
    }
    let px = ui.across_of(m.region);
    let px = px.clamp(0.0, max.0);
    let (ox, oy) = (x - sx - px, y);
    let clip = ui.rect(x, y, vw, vh);
    let mark = ui.presses_mark();
    let open = ui.region_open(Region::new(m.region, clip));
    let (cells, marks) = cells(m, &g);
    // The content is laid out from the view's top and moved by the region's scroll.
    let py = ui.scroll_of(m.region).clamp(0.0, max.1);
    let seen = |cx: f32, cy: f32| {
        cx + ox + g.cell >= x
            && cx + ox <= x + vw
            && cy + oy + g.cell >= y + py
            && cy + oy <= y + py + vh
    };
    let size = fit.map_or(dims::codex32_cell_char(class), |c| {
        c * CODEX32_CELL_CHAR_PART
    });
    // The sheet is the booklet's grid: its cells are sized for the characters they hold, so what
    // is written in them keeps its size at every text size.
    ui.fixed_text(|ui| {
        for &(cx, cy, mk) in &marks {
            if seen(cx - g.cell, cy) {
                ui.text_right(
                    cx + ox - CODEX32_MARK_GAP,
                    cy + oy,
                    g.cell,
                    size,
                    W::M,
                    Role::OnSurface,
                    mk,
                );
            }
        }
    });
    let shown: Vec<&Drawn> = cells.iter().filter(|d| seen(d.x, d.y)).collect();
    // Fills, then the thin rules, then the bold ones over them, then the front: cells share their
    // rules, as on paper.
    for d in shown.iter().filter(|d| d.pink) {
        ui.fill(
            d.x + ox,
            d.y + oy,
            g.cell,
            g.cell,
            0.0,
            Role::ChecksumContainer,
        );
    }
    thin(ui, &shown, (ox, oy), g.cell);
    for d in &shown {
        if let (Some(spot), Some(press)) = (d.spot.filter(|_| !m.hide), m.press) {
            let ink = if d.pink {
                Role::OnChecksumContainer
            } else {
                Role::OnSurface
            };
            ui.press(
                Shape::new(d.x + ox, d.y + oy, g.cell, g.cell, 0.0),
                ink.paint(),
                press(m.sheet, spot),
            );
        }
        ui.fixed_text(|ui| one(ui, d, (ox, oy), g.cell, size));
    }
    frames(ui, m, &g, &shown, (ox, oy));
    // What is panned out of the view takes no press.
    ui.clip_presses_since(mark, clip);
    let reach = if fit.is_some() {
        Extent::default()
    } else {
        Extent {
            down: max.1,
            across: max.0,
        }
    };
    ui.region_close(open, reach);
    vh
}

/// The sheet's heavy frames over its cells: the bold ones, the ones that differ, the front box.
fn frames<A: Pressed>(
    ui: &mut Ui<'_, A>,
    m: &WorksheetModel<'_, A>,
    g: &Geom,
    shown: &[&Drawn],
    (ox, oy): (f32, f32),
) {
    for d in shown.iter().filter(|d| d.bold || d.differs) {
        let c = if d.differs {
            Role::Error.paint()
        } else {
            Role::OnSurface.paint()
        };
        frame(ui, d.x + ox, d.y + oy, g.cell, CODEX32_SHEET_BOLD, c);
    }
    if let Some((fx, fy, side)) = m
        .front
        .filter(|_| !m.only_final)
        .and_then(|b| g.box_spot(&m.paper, b))
    {
        frame(
            ui,
            fx + ox,
            fy + oy,
            side,
            2.0 * CODEX32_FRONT_STROKE,
            Role::Primary.paint(),
        );
    }
}

/// The cells' thin rules, on the lines neighbours share: a vertical rule left of each cell, and
/// for each run of cells side by side the rules over and under it and the one closing it.
pub(crate) fn thin<A: Pressed>(ui: &mut Ui<'_, A>, shown: &[&Drawn], (ox, oy): (f32, f32), s: f32) {
    let px = 1.0 / ui.f;
    let mut start = None;
    for (k, d) in shown.iter().enumerate() {
        let (x, y) = (d.x + ox, d.y + oy);
        ui.vrule(x, y, s + px, Role::OutlineVariant);
        let from = *start.get_or_insert(x);
        let end = x + s;
        let joins = shown
            .get(k + 1)
            .is_some_and(|n| (n.y + oy - y).abs() < px && (n.x + ox - end).abs() < px);
        if !joins {
            ui.vrule(end, y, s + px, Role::OutlineVariant);
            ui.rule(from, y, end - from + px, Role::OutlineVariant);
            ui.rule(from, y + s, end - from + px, Role::OutlineVariant);
            start = None;
        }
    }
}

/// A rule `th` thick round the square at (x, y), centred on its edge.
pub(crate) fn frame<A: Pressed>(ui: &mut Ui<'_, A>, x: f32, y: f32, s: f32, th: f32, c: Paint) {
    let h = th / 2.0;
    ui.fill(x - h, y - h, s + th, th, 0.0, c);
    ui.fill(x - h, y + s - h, s + th, th, 0.0, c);
    ui.fill(x - h, y - h, th, s + th, 0.0, c);
    ui.fill(x + s - h, y - h, th, s + th, 0.0, c);
}

/// A cell's character, its box number top right and its letter bottom left. The character is
/// centred in what the number leaves of the cell, as the booklet's characters stand left of
/// their numbers.
pub(crate) fn one<A: Pressed>(
    ui: &mut Ui<'_, A>,
    d: &Drawn,
    (ox, oy): (f32, f32),
    s: f32,
    size: f32,
) {
    let (x, y) = (d.x + ox, d.y + oy);
    let note = CODEX32_CELL_NOTE;
    let inset = CODEX32_CELL_NOTE_INSET;
    let mut room = s;
    // On a checksum square, everything in it is in the fill's on-role.
    let note_c = if d.pink {
        Role::OnChecksumContainer
    } else {
        Role::OnSurfaceVariant
    };
    if let Some(n) = d.number {
        let n = n.to_string();
        let nw = ui.measure(note, W::R, &n);
        ui.text(
            x + s - inset - nw,
            y - CODEX32_CELL_NOTE_RISE,
            note,
            W::R,
            note_c,
            &n,
        );
        room = s - inset - nw;
    }
    if let Some((text, c)) = &d.text {
        let tw = ui.measure(size, W::M, text);
        let left = ((room - tw) / 2.0).max(inset).min((s - tw) / 2.0);
        let c = if d.pink {
            Role::OnChecksumContainer.paint()
        } else {
            *c
        };
        // The characters of the string and of its working are a secret's, but the prefix and the
        // masking dots.
        let secret = d.number.is_none_or(|b| b > 3) && text.as_str() != MASK;
        ui.marking(secret, |ui| {
            ui.text_mid(x + left, y, s, size, W::M, c, text)
        });
    }
    if let Some(l) = &d.letter {
        let lh = ui.line(note, W::R);
        ui.text(x + inset, y + s - lh, note, W::R, note_c, l);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};

    fn char_of(v: u8) -> char {
        char::from(b'a' + v % 26)
    }

    /// A worksheet of one step: 20 boxes, 13 of checksum, every cell holding a value.
    fn paper<'a>() -> Paper<'a> {
        Paper {
            chars: 20,
            len: 13,
            steps: 1,
            last_data: 7,
            hrp: b"ab",
            target: b"cdefghijklmno",
            sum_box: Box::new(|j| 4 + 7 * j),
            width: Box::new(|_| 4),
            symbol: Box::new(|b| u8::try_from(b).ok()),
            sum: Box::new(|_, i| u8::try_from(i).ok()),
            lookup: Box::new(|_, i| u8::try_from(i).ok()),
        }
    }

    fn model<'a>(hide: bool) -> WorksheetModel<'a, P> {
        WorksheetModel {
            paper: paper(),
            region: Anchor {
                scope: "test.Worksheet",
                n: 0,
            },
            char_of,
            fit: Some(24.0),
            cap: None,
            whole: false,
            follow: false,
            front: Some(5),
            hide,
            only_final: false,
            sheet: 2,
            press: Some(|sheet, spot| P(sheet + matches!(spot, Spot::Sum(..)) as u8)),
        }
    }

    /// Invariant: A sheet's cells take a press that opens their working, and none while the sheet is masked.
    /// Regression: A masked sheet whose cells still open a working that shows the characters.
    /// Owner: kit
    #[test]
    fn cells_take_presses_and_a_masked_sheet_takes_none() {
        let mut c = canvas(160);
        let shown = frame(&mut c, &at_rest(None), |ui| {
            draw(&model(false), ui, (0.0, 0.0, 600.0));
        });
        assert!(shown.hits.iter().any(|h| h.press == P(3)));
        assert!(shown.hits.iter().any(|h| h.press == P(2)));
        let mut c = canvas(160);
        let masked = frame(&mut c, &at_rest(None), |ui| {
            draw(&model(true), ui, (0.0, 0.0, 600.0));
        });
        assert!(masked.hits.is_empty());
    }

    /// Invariant: The leading cells are lettered as the booklet letters them: a to z, then aa, ab.
    /// Regression: A letter that repeats or skips at the 27th cell.
    /// Owner: kit
    #[test]
    fn the_leading_cells_are_lettered_as_the_booklet_letters_them() {
        let l: Vec<String> = [0, 1, 25, 26, 27, 31, 57]
            .iter()
            .map(|&n| letter(n))
            .collect();
        assert_eq!(l, ["a", "b", "z", "aa", "ab", "af", "bf"]);
    }
    /// Invariant: A worksheet that draws characters says the frame shows a secret, so the runtime keeps no rows of it; one that draws only dots does not.
    /// Regression: The characters are drawn as plain text, the frame is kept and its rows sit unwiped until a lock.
    /// Owner: kit
    #[test]
    fn a_worksheet_that_draws_characters_marks_its_frame_a_secret() {
        let drawn = |hide: bool| {
            let mut m = model(hide);
            // Every cell reads what the final row must read, so no cell is drawn in the clear
            // under the mask.
            m.paper.target = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                draw(&m, ui, (0.0, 0.0, 600.0));
            });
            (out.secret, c.ink().iter().any(|i| i.secret))
        };
        assert_eq!(drawn(false), (true, true));
        assert_eq!(drawn(true), (false, false));
    }
}
