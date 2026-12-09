//! The word list organism (`docs/DESIGN.md` §4, the word list): a BIP-39 list's words in order,
//! each with its place and its eleven bits, one word marked and brought into view where the list
//! was opened at it. Only the rows in view are drawn; the rest are counted by their height.

use faraday_atoms::{Pressed, Shown, Ui};
use faraday_tokens::dims::{BODY_M, GAP, GRID, SHAPE_S};
use faraday_tokens::palette::Role;

/// The model.
pub struct WordListModel<'s> {
    /// How many words the list holds.
    pub count: u16,
    /// The word at a number, from 0.
    pub word: fn(u16) -> &'static str,
    /// The word marked, by its number, as the secret it is (a word of a key).
    pub mark: Option<(u16, Shown<'s>)>,
    /// Which opening of the list this is: a new number brings the mark into view again.
    pub serial: u32,
}

/// Draws the list from (x, y), `w` wide. Returns its height.
pub fn draw<A: Pressed>(
    m: &WordListModel<'_>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let mono = BODY_M.mono();
    let row = ui.line_as(mono) + GRID;
    let place_w = ui.measure_as(mono, "0000") + GAP;
    let word_w = ui.measure_as(mono, "wwwwwwww") + GAP;
    let mut cy = y;
    for i in 0..m.count {
        let marked = m.mark.as_ref().filter(|(at, _)| *at == i);
        if let Some((_, shown)) = marked {
            let first = ui.hits_so_far();
            ui.showing(shown, |ui| {
                ui.fill(x, cy, w, row, SHAPE_S, Role::SecondaryContainer);
                draw_row(ui, (x, cy, row), (place_w, word_w), i, (m.word)(i), true);
            });
            ui.bring((x, cy, w, row), first, m.serial);
        } else if ui.shows(cy, row) {
            draw_row(ui, (x, cy, row), (place_w, word_w), i, (m.word)(i), false);
        }
        cy += row;
    }
    cy - y
}

/// One row: the place from 1, the word and its eleven bits.
fn draw_row<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, h): (f32, f32, f32),
    (place_w, word_w): (f32, f32),
    i: u16,
    word: &str,
    marked: bool,
) {
    let mono = BODY_M.mono();
    let (ink, muted) = if marked {
        (Role::OnSecondaryContainer, Role::OnSecondaryContainer)
    } else {
        (Role::OnSurface, Role::OnSurfaceVariant)
    };
    let place = (u32::from(i) + 1).to_string();
    let pw = ui.measure_as(mono, &place);
    ui.text_mid_as((x + GRID + place_w - GAP - pw, y, h), mono, muted, &place);
    ui.text_mid_as((x + GRID + place_w, y, h), mono, ink, word);
    let bits = format!("{i:011b}");
    ui.text_mid_as((x + GRID + place_w + word_w, y, h), mono, muted, &bits);
}
