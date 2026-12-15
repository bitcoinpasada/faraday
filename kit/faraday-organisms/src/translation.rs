//! The translation worksheet organism (09 §3.3; `docs/CODEX32.md` §6.4.4, §7.2, §7.3): a derived
//! share's, or the secret's, worksheet as the booklet draws it. For each of the k strings it is
//! made from, the string's row (bolded, as given) and under it the row translated by its symbol (a
//! GF(32) product, on the raised-surface fill, as the booklet's grey rows read from a table), the
//! symbol drawn in the booklet's second alphabet at the row's start; last, the sum row, the new
//! string, bolded. Columns are the string's boxes from box 4, in groups of four; each pair of rows
//! stands apart from the next by a group's gap. The checksum's columns of the bolded rows are on
//! the checksum container, as a string's checksum boxes are.
//!
//! Where the model fits, the sheet is drawn whole at the largest cell the width holds (on a window
//! with more than one column); else at the class's cell in a view as wide as its column that pans
//! across and follows the box being entered in a timed move (`faraday_atoms::follow`). Drawing
//! only: every value is read from the model's closures, and nothing here computes but the cells'
//! places.

use faraday_atoms::hits::Shape;
use faraday_atoms::region::{Extent, Region};
use faraday_atoms::ui::W;
use faraday_atoms::{Anchor, Pressed, Ui};
use faraday_tokens::dims::{
    self, CODEX32_CELL_CHAR_PART, CODEX32_CELL_FIT_MAX, CODEX32_CELL_FIT_MIN,
    CODEX32_CELL_FIT_STEP, CODEX32_FRONT_STROKE, CODEX32_LABEL_W, CODEX32_SHEET_BOLD,
    CODEX32_SHEET_GAP, GAP_SMALL,
};
use faraday_tokens::palette::Role;

use crate::worksheet::{Drawn, MASK, frame, one, thin};

/// The first box a translation worksheet draws: the header's threshold.
const FIRST: usize = 4;

/// What drawing reads of a translation worksheet: its shape, and its cells through the closures
/// the owner of the worksheet lends (each holds a borrow of it), never copied.
pub struct Tally<'a> {
    /// Characters in a string, `ms1` included.
    pub chars: usize,
    /// The last box before the checksum.
    pub last_data: usize,
    /// The strings it is made from: k.
    pub inputs: usize,
    /// Input `i`'s share index, as the booklet writes it (a capital).
    pub name: Box<dyn Fn(usize) -> char + 'a>,
    /// The share index it makes, as the booklet writes it (`S` for the secret).
    pub target: char,
    /// Input `i`'s symbol, a value 0 to 31.
    pub symbol: Box<dyn Fn(usize) -> u8 + 'a>,
    /// Input `i`'s character at box `b`, once given.
    pub given: Box<dyn Fn(usize, usize) -> Option<u8> + 'a>,
    /// Input `i`'s character at box `b` times its symbol, once given.
    pub translated: Box<dyn Fn(usize, usize) -> Option<u8> + 'a>,
    /// The new string's character at box `b`, once every input's is given.
    pub sum: Box<dyn Fn(usize) -> Option<u8> + 'a>,
}

/// A cell of a translation worksheet a press can open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Input `i`'s symbol.
    Symbol(u8),
    /// Input `i`'s character at box `b`, as given or translated.
    Translated(u8, u8),
    /// The new string's character at box `b`.
    Sum(u8),
}

/// The model.
pub struct TranslationModel<'s, A> {
    /// The sheet.
    pub tally: Tally<'s>,
    /// The region of the sheet's view, which keeps where it is panned.
    pub region: Anchor,
    /// A value 0 to 31 as the character the booklet writes.
    pub char_of: fn(u8) -> char,
    /// A value 0 to 31 as the booklet's second alphabet writes it (`code2`).
    pub glyph_of: fn(u8) -> char,
    /// The box being entered: the input and its box, outlined in the accent; the view follows it.
    pub front: Option<(usize, usize)>,
    /// Characters are drawn as dots.
    pub hide: bool,
    /// The sheet's number, for the cells' presses.
    pub sheet: u8,
    /// What a press on a cell sends, where a press opens its working.
    pub press: Option<fn(u8, Mark) -> A>,
}

/// Where the cells are, by the cell's side: arithmetic on box and row numbers.
#[derive(Clone, Copy)]
struct Geom {
    cell: f32,
    gap: f32,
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

    /// The left edge of box `b`'s column, from the sheet's left.
    fn col(&self, b: usize) -> f32 {
        let i = b - FIRST;
        let groups = (b - 1) / 4 - (FIRST - 1) / 4;
        self.pad + i as f32 * self.cell + groups as f32 * self.gap
    }

    /// The top of row `r`: rows go in pairs (a string and its translation), the sum row after.
    fn row(&self, r: usize) -> f32 {
        self.pad + r as f32 * self.cell + (r / 2) as f32 * self.gap
    }

    /// The whole sheet's size: across and down.
    fn size(&self, t: &Tally<'_>) -> (f32, f32) {
        (
            self.col(t.chars) + self.cell + self.pad,
            self.row(2 * t.inputs) + self.cell + self.pad,
        )
    }
}

/// The largest whole cell from `CODEX32_CELL_FIT_MIN` to `CODEX32_CELL_FIT_MAX` at which the
/// sheet's width fits `w`, or none where it does not at the least.
fn fit_cell(t: &Tally<'_>, w: f32) -> Option<f32> {
    let mut cell = CODEX32_CELL_FIT_MAX;
    while cell >= CODEX32_CELL_FIT_MIN {
        if Geom::at(cell).size(t).0 <= w {
            return Some(cell);
        }
        cell -= CODEX32_CELL_FIT_STEP;
    }
    None
}

/// Every cell of the sheet, with what a press on it opens and whether it is a translated row's.
fn cells<A>(m: &TranslationModel<'_, A>, g: &Geom) -> Vec<(Drawn, Option<Mark>, bool)> {
    let t = &m.tally;
    let shown = |v: Option<u8>| {
        v.map(|v| {
            let s = if m.hide {
                MASK.to_string()
            } else {
                (m.char_of)(v).to_ascii_uppercase().to_string()
            };
            (s, Role::OnSurface.paint())
        })
    };
    let mut out = Vec::new();
    let mut push = |b: usize, r: usize, v: Option<u8>, bold: bool, mark: Mark, table: bool| {
        out.push((
            Drawn {
                x: g.col(b),
                y: g.row(r),
                text: shown(v),
                bold,
                pink: bold && b > t.last_data,
                // The string's boxes are numbered on its first row and on the sum row.
                number: (bold && (r == 0 || r == 2 * t.inputs)).then_some(b),
                letter: None,
                differs: false,
                spot: None,
            },
            v.is_some().then_some(mark),
            table,
        ));
    };
    for i in 0..t.inputs {
        for b in FIRST..=t.chars {
            let mark = Mark::Translated(i as u8, b as u8);
            push(b, 2 * i, (t.given)(i, b), true, mark, false);
            push(b, 2 * i + 1, (t.translated)(i, b), false, mark, true);
        }
    }
    for b in FIRST..=t.chars {
        push(b, 2 * t.inputs, (t.sum)(b), true, Mark::Sum(b as u8), false);
    }
    out
}

/// Draws the sheet at (x, y), `w` wide: the rows' names in a column at the left, the cells beside
/// them, whole at the fitted cell where the width holds it, else panning across in a view.
/// Returns the height drawn.
pub fn draw<A: Pressed>(
    m: &TranslationModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let t = &m.tally;
    let class = ui.class();
    let room = (w - CODEX32_LABEL_W).max(0.0);
    let fit = (!ui.compact).then(|| fit_cell(t, room)).flatten();
    let g = Geom::at(fit.unwrap_or_else(|| dims::codex32_cell(class)));
    let (cw, ch) = g.size(t);
    let vw = room.min(cw);
    let max = (cw - vw).max(0.0);
    let gx = x + CODEX32_LABEL_W;
    // The box being entered is brought in when it changes, in a timed move.
    if let (Some((i, b)), None) = (m.front, fit)
        && (FIRST..=t.chars).contains(&b)
    {
        let key = u32::try_from(i * 256 + b + 1).unwrap_or(1);
        let (left, side) = (g.col(b), g.cell);
        ui.follow_view(m.region, key, |(px, py)| {
            let margin = ((vw - side) / 2.0).max(0.0).min(g.cell);
            let px = if left - margin < px {
                left - margin
            } else if left + side + margin > px + vw {
                (left + side + margin - vw).min(left - margin)
            } else {
                px
            };
            (px.clamp(0.0, max), py)
        });
    }
    let px = ui.across_of(m.region).clamp(0.0, max);
    let size = fit.map_or(dims::codex32_cell_char(class), |c| {
        c * CODEX32_CELL_CHAR_PART
    });
    names(m, ui, (x, y), &g, size);
    let (ox, oy) = (gx - px, y);
    let clip = ui.rect(gx, y, vw, ch);
    let mark = ui.presses_mark();
    let open = ui.region_open(Region::new(m.region, clip));
    let all = cells(m, &g);
    let seen = |d: &Drawn| d.x + ox + g.cell >= gx && d.x + ox <= gx + vw;
    let shown: Vec<&(Drawn, Option<Mark>, bool)> = all.iter().filter(|c| seen(&c.0)).collect();
    for (d, _, table) in &shown {
        if d.pink || *table {
            let fill = if d.pink {
                Role::ChecksumContainer
            } else {
                Role::SurfaceContainerHighest
            };
            ui.fill(d.x + ox, d.y + oy, g.cell, g.cell, 0.0, fill);
        }
    }
    let drawn: Vec<&Drawn> = shown.iter().map(|c| &c.0).collect();
    thin(ui, &drawn, (ox, oy), g.cell);
    for (d, spot, _) in &shown {
        if let (Some(spot), Some(press), false) = (spot, m.press, m.hide) {
            let ink = if d.pink {
                Role::OnChecksumContainer
            } else {
                Role::OnSurface
            };
            ui.press(
                Shape::new(d.x + ox, d.y + oy, g.cell, g.cell, 0.0),
                ink.paint(),
                press(m.sheet, *spot),
            );
        }
        ui.fixed_text(|ui| one(ui, d, (ox, oy), g.cell, size));
    }
    for d in drawn.iter().filter(|d| d.bold) {
        frame(
            ui,
            d.x + ox,
            d.y + oy,
            g.cell,
            CODEX32_SHEET_BOLD,
            Role::OnSurface.paint(),
        );
    }
    if let Some((i, b)) = m.front.filter(|(_, b)| (FIRST..=t.chars).contains(b)) {
        frame(
            ui,
            g.col(b) + ox,
            g.row(2 * i) + oy,
            g.cell,
            2.0 * CODEX32_FRONT_STROKE,
            Role::Primary.paint(),
        );
    }
    // What is panned out of the view takes no press.
    ui.clip_presses_since(mark, clip);
    ui.region_close(
        open,
        Extent {
            down: 0.0,
            across: max,
        },
    );
    ch
}

/// The rows' names in the column at the left: each input's share index, its translated row's
/// `×` and symbol (a press opens how the symbol was made), and `=` and the new string's index.
fn names<A: Pressed>(
    m: &TranslationModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y): (f32, f32),
    g: &Geom,
    size: f32,
) {
    let t = &m.tally;
    let s = g.cell;
    let right = x + CODEX32_LABEL_W - GAP_SMALL;
    ui.fixed_text(|ui| {
        for i in 0..t.inputs {
            let name = (t.name)(i).to_string();
            ui.text_right(
                right,
                y + g.row(2 * i),
                s,
                size,
                W::M,
                Role::OnSurface,
                &name,
            );
            let ry = y + g.row(2 * i + 1);
            let glyph = (m.glyph_of)((t.symbol)(i)).to_string();
            // The symbol in a square of its own, as the booklet writes it at the row's start.
            let gx = right - s;
            frame(
                ui,
                gx,
                ry,
                s,
                CODEX32_SHEET_BOLD / 2.0,
                Role::OnSurface.paint(),
            );
            let gw = ui.measure(size, W::M, &glyph);
            ui.text_mid(
                gx + (s - gw) / 2.0,
                ry,
                s,
                size,
                W::M,
                Role::OnSurface,
                &glyph,
            );
            if let Some(press) = m.press {
                ui.press(
                    Shape::new(gx, ry, s, s, 0.0),
                    Role::OnSurface.paint(),
                    press(m.sheet, Mark::Symbol(i as u8)),
                );
            }
            let times = "\u{d7}";
            let tw = ui.measure(size, W::M, times);
            ui.text_mid(
                gx - GAP_SMALL - tw,
                ry,
                s,
                size,
                W::M,
                Role::OnSurfaceVariant,
                times,
            );
        }
        let last = format!("= {}", t.target); // public text: the sum row's mark and the share index it makes
        ui.text_right(
            right,
            y + g.row(2 * t.inputs),
            s,
            size,
            W::M,
            Role::OnSurface,
            &last,
        );
    });
}
