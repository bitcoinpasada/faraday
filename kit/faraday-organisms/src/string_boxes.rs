//! The string boxes organism (09 §3.3): a share's string as the booklet writes it, in boxes each
//! numbered above it, groups of four, `ms1` first, wrapping to the width: the header outlined, the
//! checksum pink, the front box in the accent (`main`'s `string_boxes`). Drawing only: every value
//! is read from the model, and nothing here works out more than where a box goes.

use faraday_atoms::hits::Shape;
use faraday_atoms::ui::W;
use faraday_atoms::{Pressed, Ui};
use faraday_tokens::dims::{
    CODEX32_BOX_GAP, CODEX32_FRONT_STROKE, CODEX32_GROUP_GAP, CODEX32_NUMBER_ROW, CODEX32_RADIUS,
    CODEX32_ROW_GAP, CODEX32_STRING_BOX_MAX, CODEX32_STRING_BOX_MIN, CODEX32_STRING_CHAR_PART,
    CODEX32_STRING_NUMBER, CODEX32_STRING_ROWS, GAP,
};
use faraday_tokens::palette::{Paint, Role};

use crate::worksheet::Spot;

/// The string's fixed prefix.
const PREFIX: &[u8] = b"ms1";

/// The model.
pub struct StringBoxesModel<'s, A> {
    /// The string's characters, with `ms1`.
    pub chars: usize,
    /// The last box of data; those after it are the checksum.
    pub last_data: usize,
    /// The symbol in box `b`, if it holds one.
    pub symbol: Box<dyn Fn(usize) -> Option<u8> + 's>,
    /// A value 0 to 31 as the character the booklet writes.
    pub char_of: fn(u8) -> char,
    /// The box being filled, outlined in the accent.
    pub front: Option<usize>,
    /// Characters are drawn as dots.
    pub hide: bool,
    /// The sheet's number, for the boxes' presses.
    pub sheet: u8,
    /// What a press on a box sends: its working opens.
    pub press: Option<fn(u8, Spot) -> A>,
}

/// The left of box `b` in a row that starts at box `from`.
fn box_x(x: f32, from: usize, b: usize, side: f32) -> f32 {
    let pitch = side + CODEX32_BOX_GAP;
    let groups = (b - 1) / 4 - (from - 1) / 4;
    x + (b - from) as f32 * pitch + groups as f32 * (CODEX32_GROUP_GAP - CODEX32_BOX_GAP)
}

/// How many boxes and how large, as the width gives: as many a row as fit at least the least
/// side, else the most whole groups of four at the least side (four at the least).
fn layout(w: f32) -> (f32, usize) {
    for &per in &CODEX32_STRING_ROWS {
        let gaps = box_x(0.0, 1, per, 0.0);
        let side = ((w - gaps) / per as f32)
            .floor()
            .min(CODEX32_STRING_BOX_MAX);
        if side >= CODEX32_STRING_BOX_MIN {
            return (side, per);
        }
    }
    (CODEX32_STRING_BOX_MIN, 4)
}

fn frame<A: Pressed>(ui: &mut Ui<'_, A>, x: f32, y: f32, s: f32, th: f32, c: Paint) {
    let h = th / 2.0;
    ui.fill(x - h, y - h, s + th, th, 0.0, c);
    ui.fill(x - h, y + s - h, s + th, th, 0.0, c);
    ui.fill(x - h, y - h, th, s + th, 0.0, c);
    ui.fill(x + s - h, y - h, th, s + th, 0.0, c);
}

/// Draws the model from (x, y), `w` wide. Returns its height.
pub fn draw<A: Pressed>(
    m: &StringBoxesModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let (side, per) = layout(w);
    let size = side * CODEX32_STRING_CHAR_PART;
    let number_row = ui.line(CODEX32_STRING_NUMBER, W::R).max(CODEX32_NUMBER_ROW);
    let mut cy = y;
    let mut from = 1;
    ui.fixed_text(|ui| {
        while from <= m.chars {
            let to = (from + per - 1).min(m.chars);
            // Every box carries its number, centred over it, smaller than the characters.
            for n in from..=to {
                let label = n.to_string();
                let nw = ui.measure(CODEX32_STRING_NUMBER, W::R, &label);
                let nx = box_x(x, from, n, side) + (side - nw) / 2.0;
                ui.text(
                    nx,
                    cy,
                    CODEX32_STRING_NUMBER,
                    W::R,
                    Role::OnSurfaceVariant,
                    &label,
                );
            }
            let ry = cy + number_row;
            for n in from..=to {
                let bx = box_x(x, from, n, side);
                let pink = n > m.last_data && n > 3;
                if pink {
                    ui.fill(bx, ry, side, side, CODEX32_RADIUS, Role::ChecksumContainer);
                }
                ui.stroke(bx, ry, side, side, CODEX32_RADIUS, Role::Outline);
                let (text, ink) = if n <= 3 {
                    (
                        char::from(PREFIX[n - 1]).to_string(),
                        Role::OnSurfaceVariant,
                    )
                } else if let Some(v) = (m.symbol)(n) {
                    let shown = if m.hide { '\u{2022}' } else { (m.char_of)(v) };
                    let ink = if pink {
                        Role::OnChecksumContainer
                    } else {
                        Role::OnSurface
                    };
                    (shown.to_string(), ink)
                } else {
                    (String::new(), Role::OnSurface)
                };
                if !text.is_empty() {
                    let cw = ui.measure(size, W::S, &text);
                    // A character of the string is a secret's unless it is a dot or the prefix.
                    let secret = n > 3 && !m.hide;
                    ui.marking(secret, |ui| {
                        ui.text_mid(bx + (side - cw) / 2.0, ry, side, size, W::S, ink, &text);
                    });
                }
                if let (true, Some(press), false) = (n >= 4, m.press, m.hide) {
                    ui.press(
                        Shape::new(bx, ry, side, side, 0.0),
                        ink.paint(),
                        press(m.sheet, Spot::Given(u8::try_from(n).unwrap_or(0))),
                    );
                }
                if m.front == Some(n) {
                    frame(
                        ui,
                        bx,
                        ry,
                        side,
                        2.0 * CODEX32_FRONT_STROKE,
                        Role::Primary.paint(),
                    );
                }
            }
            cy = ry + side + CODEX32_ROW_GAP;
            from = to + 1;
        }
    });
    cy - y + GAP
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};

    fn model(hide: bool) -> StringBoxesModel<'static, P> {
        StringBoxesModel {
            chars: 20,
            last_data: 7,
            symbol: Box::new(|b| u8::try_from(b).ok()),
            char_of: |v| char::from(b'a' + v % 26),
            front: Some(5),
            hide,
            sheet: 1,
            press: None,
        }
    }

    /// Invariant: Share boxes that draw characters say the frame shows a secret, so the runtime keeps no rows of it; boxes of dots, or of the prefix alone, do not.
    /// Regression: The characters are drawn as plain text, the frame is kept and its rows sit unwiped until a lock.
    /// Owner: kit
    #[test]
    fn share_boxes_that_draw_characters_mark_their_frame_a_secret() {
        let drawn = |m: &StringBoxesModel<'_, P>| {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                draw(m, ui, (0.0, 0.0, 600.0));
            });
            (out.secret, c.ink().iter().any(|i| i.secret))
        };
        assert_eq!(drawn(&model(false)), (true, true));
        assert_eq!(drawn(&model(true)), (false, false));
        let mut empty = model(false);
        empty.symbol = Box::new(|_| None);
        assert_eq!(drawn(&empty), (false, false));
    }
}
