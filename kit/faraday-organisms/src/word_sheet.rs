//! The word-list sheet organism (`docs/DESIGN.md` §4, the word-list sheet): a tab for each list
//! and Back at its head, a search field and what the list or the search holds under them, then
//! the words the search finds (every word while it is empty) in rows of number, code and word, in
//! the mono face, the marked word lit. A press beside the sheet closes it, as Back does. Only the
//! rows in view are drawn; the rest are counted by their height. The words come in the model as
//! data: the organism names no feature and no list.

use faraday_atoms::button::{self, ButtonModel};
use faraday_atoms::frame_out::Close;
use faraday_atoms::region::Region;
use faraday_atoms::{Anchor, Plain, Pressed, Shown, Ui};
use faraday_molecules::tabs::{self, TabsModel};
use faraday_tokens::dims::{
    BODY_M, BUTTON_H, ELEVATION_DIALOG, GAP, GRID, LABEL_M, SEARCH_FIELD_MAX, SHAPE_S, SHAPE_XL,
    TAB_H, TEXT_FIELD, WORD_BACK, WORD_BACK_SMALL, WORD_BODY_INSET, WORD_CODE_AT, WORD_HEADS_LINE,
    WORD_NUMBER_AT, WORD_ROW_TOP, WORD_ROWS_TAIL, WORD_SHEET_ABOVE, WORD_SHEET_EDGE,
    WORD_SHEET_FOOT, WORD_SHEET_HEAD, WORD_SHEET_MAX, WORD_SHEET_PAD, WORD_SHEET_SIDE,
    WORD_TABS_AFTER, WORD_WORD_AT,
};
use faraday_tokens::palette::Role;

use crate::guide::{Find, find_field};

/// What names a word of the list besides its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// The word's place in bits, highest first, `n` of them (BIP-39: 11).
    Bits(u8),
    /// The dice that roll the word, first die first, `n` of them (an EFF list: 5 or 4).
    Dice(u8),
}

impl Code {
    /// The code of the word at `index` (from 0) in a buffer: the characters, and how many.
    fn fill(self, index: usize) -> ([u8; 16], usize) {
        let mut buf = [b'0'; 16];
        let n = match self {
            Code::Bits(n) | Code::Dice(n) => usize::from(n).min(buf.len()),
        };
        match self {
            Code::Bits(_) => {
                for (k, c) in buf.iter_mut().take(n).enumerate() {
                    *c = if (index >> (n - 1 - k)) & 1 == 1 {
                        b'1'
                    } else {
                        b'0'
                    };
                }
            }
            Code::Dice(_) => {
                let mut rest = index;
                for c in buf.iter_mut().take(n).rev() {
                    *c = b'1' + (rest % 6) as u8;
                    rest /= 6;
                }
            }
        }
        (buf, n)
    }

    /// The code of the word at `index` (from 0), as the sheet shows it.
    #[must_use]
    pub fn of(self, index: usize) -> String {
        let (buf, n) = self.fill(index);
        buf.iter().take(n).map(|b| char::from(*b)).collect()
    }

    /// Whether the code of the word at `index` begins with `find`, without making it a string.
    #[must_use]
    pub fn begins(self, index: usize, find: &str) -> bool {
        let (buf, n) = self.fill(index);
        find.len() <= n && find.as_bytes() == &buf[..find.len()]
    }
}

/// The sheet's model.
pub struct WordSheetModel<'s, A> {
    /// A tab for each list; the one on show is `on`.
    pub tabs: TabsModel<'s, A>,
    /// Back, at the head's end.
    pub back: ButtonModel<'s, A>,
    /// The search field's words and press.
    pub find: Find<'s, A>,
    /// What the list holds or the search found: "2048 words", "3 found".
    pub about: Shown<'s>,
    /// The column heads: number, code, word.
    pub heads: [Shown<'s>; 3],
    /// The list's words, in order.
    pub words: &'static [&'static str],
    /// The places (from 0) of the words to show, in order: every word while nothing is typed.
    pub found: &'s [u16],
    /// What names a word besides its number.
    pub code: Code,
    /// The word marked, by its place.
    pub mark: Option<u16>,
    /// The press that marks the word at a place.
    pub pick: fn(u16) -> A,
    /// The press beside the sheet, which closes it.
    pub beside: A,
    /// What Back and Escape do over it.
    pub close: Close<A>,
    /// Keys the scroll of the rows.
    pub scroll: Anchor,
    /// Registered at the marked row, so that a feature can bring it into view.
    pub target: Anchor,
}

/// Draws the sheet in a frame `w` by `h`: nearly all of it on a small panel, elsewhere centred and
/// at most 860 wide.
pub fn draw<A: Pressed>(m: &WordSheetModel<'_, A>, ui: &mut Ui<'_, A>, (w, h): (f32, f32)) {
    let (sw, sh, pad) = if ui.compact {
        (
            w - 2.0 * WORD_SHEET_EDGE,
            h - 2.0 * WORD_SHEET_EDGE,
            WORD_SHEET_HEAD,
        )
    } else {
        (
            (w - WORD_SHEET_SIDE).min(WORD_SHEET_MAX),
            h - WORD_SHEET_ABOVE,
            WORD_SHEET_PAD,
        )
    };
    let (x, y) = ((w - sw) / 2.0, (h - sh) / 2.0);
    ui.press_plain((x, y, sw, sh), Plain::Beside, m.beside.clone());
    ui.shadow(x, y, sw, sh, SHAPE_XL, ELEVATION_DIALOG);
    ui.fill(x, y, sw, sh, SHAPE_XL, Role::SurfaceContainerHigh);
    if ui.theme.is_high_contrast() {
        ui.stroke(x, y, sw, sh, SHAPE_XL, Role::Outline);
    }
    // The tabs, and Back at the head's end; on a small panel the tabs take what Back leaves.
    let back_w = if ui.compact {
        WORD_BACK_SMALL
    } else {
        WORD_BACK
    };
    button::draw(
        &m.back,
        ui,
        (
            x + sw - pad - back_w,
            y + WORD_SHEET_HEAD,
            Some(back_w),
            BUTTON_H,
        ),
    );
    let tabs_w = sw - 2.0 * pad - back_w - GAP;
    let tabs_h = tabs::draw(&m.tabs, ui, (x + pad, y + WORD_SHEET_HEAD, tabs_w, TAB_H));
    let (bx, bw) = (
        x + pad + WORD_BODY_INSET,
        sw - 2.0 * (pad + WORD_BODY_INSET),
    );
    let mut cy = y + WORD_SHEET_HEAD + tabs_h + WORD_TABS_AFTER;
    // The search field at the row's start, and what the list holds or the search found at its end.
    // A small panel has no keyboard to type in: it shows no field until something is typed.
    if !ui.compact || !m.find.typed.as_str().is_empty() {
        let fw = (bw / 2.0).min(SEARCH_FIELD_MAX);
        find_field(ui, (bx, cy, fw), &m.find);
        let room = bw - fw - GAP;
        let about = ui.fit_as(BODY_M, m.about.as_str(), room);
        ui.text_right_as(
            (bx + bw, cy, TEXT_FIELD),
            BODY_M,
            Role::OnSurfaceVariant,
            &about,
        );
        cy += TEXT_FIELD + GAP;
    } else {
        ui.text_as(bx, cy, BODY_M, Role::OnSurfaceVariant, m.about.as_str());
        cy += ui.line_as(BODY_M) + GAP;
    }
    // The columns: number, code, word.
    let mono = BODY_M.mono();
    let num_w = ui.measure_as(mono, "0000");
    let code_w = ui.measure_as(mono, &m.code.of(0));
    let (nx, cx, wx) = (
        bx + WORD_NUMBER_AT,
        bx + WORD_CODE_AT + num_w,
        bx + WORD_WORD_AT + num_w + code_w,
    );
    for (at, head) in [nx, cx, wx].into_iter().zip(&m.heads) {
        ui.text_as(at, cy, LABEL_M, Role::OnSurfaceVariant, head.as_str());
    }
    cy += ui.advance_as(LABEL_M, WORD_HEADS_LINE);
    ui.rule(bx, cy - WORD_ROW_TOP, bw, Role::OutlineVariant);
    let top = cy;
    let view = (y + sh - WORD_SHEET_FOOT - top).max(ui.line_as(mono) + GRID);
    let row = ui.line_as(mono) + GRID;
    let clip = ui.rect(x, top, sw, view);
    let mark = ui.presses_mark();
    ui.region(
        Region::new(m.scroll, clip).on(Role::SurfaceContainerHigh),
        |ui| {
            let content = m.found.len() as f32 * row + WORD_ROWS_TAIL;
            let rows = visible(ui, top, row, m.found.len());
            // The marked row's place, told whether or not the row is drawn: a word far down is
            // brought into view from it.
            if let Some(at) = m
                .mark
                .and_then(|mark| m.found.iter().position(|&i| i == mark))
            {
                let ry = top + WORD_ROW_TOP + at as f32 * row;
                let at = ui.rect(bx, ry, bw, row);
                ui.anchor_at(m.target, at);
            }
            for (r, &i) in m.found.iter().enumerate().take(rows.end).skip(rows.start) {
                let ry = top + WORD_ROW_TOP + r as f32 * row;
                let marked = m.mark == Some(i);
                if marked {
                    ui.fill(bx, ry, bw, row - 2.0, SHAPE_S, Role::SecondaryContainer);
                }
                let (muted, ink) = if marked {
                    (Role::OnSecondaryContainer, Role::OnSecondaryContainer)
                } else {
                    (Role::OnSurfaceVariant, Role::OnSurface)
                };
                let number = (usize::from(i) + 1).to_string();
                let nw = ui.measure_as(mono, &number);
                ui.text_mid_as((nx + num_w - nw, ry, row - 2.0), mono, muted, &number);
                ui.text_mid_as((cx, ry, row - 2.0), mono, muted, &m.code.of(usize::from(i)));
                let word = m.words.get(usize::from(i)).copied().unwrap_or("");
                ui.text_fit_as((wx, ry, row - 2.0, bx + bw - wx), mono, ink, word);
                ui.press_box(bx, ry, bw, row - 2.0, (m.pick)(i));
            }
            (content - view).max(0.0)
        },
    );
    // What is scrolled out of the rows' view takes no press.
    ui.clip_presses_since(mark, clip);
    ui.close(m.close.clone());
}

/// The rows of `count` that the region's view can show: the places (not words) from the first
/// that meets the clip to the last.
fn visible<A: Pressed>(
    ui: &Ui<'_, A>,
    top: f32,
    row: f32,
    count: usize,
) -> core::ops::Range<usize> {
    let first = (0..count).find(|r| ui.shows(top + WORD_ROW_TOP + *r as f32 * row, row));
    let Some(first) = first else {
        return 0..0;
    };
    let last = (first..count)
        .find(|r| !ui.shows(top + WORD_ROW_TOP + *r as f32 * row, row))
        .unwrap_or(count);
    first..last
}
