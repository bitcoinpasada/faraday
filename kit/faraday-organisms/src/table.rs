//! The table block (`docs/LAYOUT.md` §17): rows of cells in columns, each column as wide as its
//! widest cell, at the start of the column it is placed in. A page declares the columns' headings
//! and the rows' cells as values ([`TableModel`], through `Block::Table`); this draws them and
//! never leaves a page to measure or place a column. A table wider than the width it is given
//! wraps its widest start-aligned column (never cut, never scrolled). A row that takes a press is
//! a touch target tall at least, its press over the whole row.

use faraday_atoms::button::ButtonModel;
use faraday_atoms::{Offered, Pressed, Shown, Ui};
use faraday_tokens::dims::{BODY_S, BUTTON_H, GAP, GAP_SMALL, TOUCH};
use faraday_tokens::palette::Role;

/// One column: its heading and how its cells are set.
pub struct TableColumn<'s> {
    /// The heading, in the muted tone; empty for none (a table whose columns no heading is
    /// needed to name draws no heading band).
    pub heading: Shown<'s>,
    /// Whether the cells end at the column's end (amounts, indexes) rather than start at its
    /// start (addresses, text).
    pub end: bool,
    /// Whether the cells are in the mono face.
    pub mono: bool,
    /// Whether the cells are in the muted tone (a label column).
    pub muted: bool,
}

/// One row: a cell for each column, and what a press on the row does.
pub struct TableRow<'s, A> {
    /// The cells, in the columns' order; a missing one is empty.
    pub cells: Vec<Shown<'s>>,
    /// What a press on the row does.
    pub offered: Offered<A>,
    /// A control of the row, drawn by the kit as a button under its cells, at the table's start
    /// (a private key's reveal): the row's own press is not it.
    pub action: Option<ButtonModel<'s, A>>,
}

/// A table: its columns and its rows.
pub struct TableModel<'s, A> {
    /// The columns, in order.
    pub columns: Vec<TableColumn<'s>>,
    /// The rows, in order.
    pub rows: Vec<TableRow<'s, A>>,
}

/// The narrowest a wrapped column is made.
const WRAPPED_MIN: f32 = TOUCH;

/// Draws the table from (x, y), no wider than `w`. Returns the height it took.
pub fn draw<A: Pressed>(
    m: &TableModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let n = m.columns.len();
    if n == 0 {
        return 0.0;
    }
    let face = |c: &TableColumn<'_>| if c.mono { BODY_S.mono() } else { BODY_S };
    let cell = |r: &TableRow<'_, A>, i: usize| r.cells.get(i).map_or("", Shown::as_str).to_owned();
    let mut cw: Vec<f32> = (0..n)
        .map(|i| {
            let c = &m.columns[i];
            m.rows
                .iter()
                .map(|r| ui.measure_as(face(c), &cell(r, i)))
                .fold(ui.measure_as(BODY_S, c.heading.as_str()), f32::max)
        })
        .collect();
    let total = cw.iter().sum::<f32>() + GAP * (n - 1) as f32;
    if total > w
        && let Some(k) = (0..n)
            .filter(|&i| !m.columns[i].end)
            .max_by(|&a, &b| cw[a].total_cmp(&cw[b]))
    {
        cw[k] = (w - (total - cw[k])).max(WRAPPED_MIN);
    }
    let mut left = Vec::with_capacity(n);
    let mut at = x;
    for c in &cw {
        left.push(at);
        at += c + GAP;
    }
    let width = at - GAP - x;
    let mut cy = y;
    if m.columns.iter().any(|c| !c.heading.as_str().is_empty()) {
        for (i, c) in m.columns.iter().enumerate() {
            ui.showing(&c.heading, |ui| {
                if c.end {
                    let line = ui.line_as(BODY_S);
                    ui.text_right_as(
                        (left[i] + cw[i], cy, line),
                        BODY_S,
                        Role::OnSurfaceVariant,
                        c.heading.as_str(),
                    );
                } else {
                    ui.text_as(
                        left[i],
                        cy,
                        BODY_S,
                        Role::OnSurfaceVariant,
                        c.heading.as_str(),
                    );
                }
            });
        }
        cy += ui.line_as(BODY_S) + GAP_SMALL;
        ui.rule(x, cy, width, Role::OutlineVariant);
        cy += GAP_SMALL;
    }
    for r in &m.rows {
        let texts: Vec<String> = (0..n).map(|i| cell(r, i)).collect();
        let laid: Vec<_> = (0..n)
            .map(|i| ui.wrapped_as(face(&m.columns[i]), &texts[i], cw[i]))
            .collect();
        let h = laid.iter().map(|l| l.h).fold(0.0, f32::max);
        let pressable = !matches!(r.offered, Offered::No);
        let pad = if pressable {
            ((TOUCH - h) / 2.0).max(GAP_SMALL)
        } else {
            GAP_SMALL
        };
        let bh = ui.button_height(BUTTON_H);
        let tall = h + 2.0 * pad + if r.action.is_some() { bh } else { 0.0 };
        // A row out of view is passed over, its height alone counted.
        if !ui.shows(cy, tall) {
            cy += tall;
            continue;
        }
        ui.offered(&r.offered, |ui, press, _| {
            if let Some(a) = press {
                ui.press_box(x, cy, width, h + 2.0 * pad, a);
            }
        });
        for (i, c) in m.columns.iter().enumerate() {
            let color = if c.muted {
                Role::OnSurfaceVariant
            } else {
                Role::OnSurface
            };
            let shown = r.cells.get(i);
            let draw_cell = |ui: &mut Ui<'_, A>| {
                if c.end {
                    ui.text_right_as(
                        (left[i] + cw[i], cy + pad, laid[i].h),
                        face(c),
                        color,
                        &texts[i],
                    );
                } else {
                    ui.draw_wrapped((left[i], cy + pad), color, &laid[i]);
                }
            };
            match shown {
                Some(s) => ui.showing(s, draw_cell),
                None => draw_cell(ui),
            }
        }
        cy += h + 2.0 * pad;
        if let Some(b) = &r.action {
            faraday_atoms::button::draw(b, ui, (x, cy - pad, None, bh));
            cy += bh;
        }
    }
    cy - y
}
