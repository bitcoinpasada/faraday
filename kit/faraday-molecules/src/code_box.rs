//! The code box molecule: the exact characters of a value, in the mono face on a tinted,
//! rounded box (`docs/DESIGN.md` §4.3; 09 §3.2).

use faraday_atoms::{Pressed, Shown, Ui, W};
use faraday_tokens::dims::{BODY_M, BODY_S, GAP, GAP_SMALL, RADIUS_SMALL};
use faraday_tokens::palette::Role;

/// A value in its code box, with the text before it if any.
pub struct CodeBoxModel<'s> {
    /// The text before the box, regular; empty for the box alone.
    pub lead: Shown<'s>,
    /// The value, as it is written.
    pub code: Shown<'s>,
    /// How large both are set.
    pub size: Size,
}

/// How large a code box and its lead are set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// Material's body medium.
    Body,
    /// Material's body small.
    Small,
}

/// Bytes in hex pairs, a space between, under what they are.
pub struct BytesModel<'s> {
    /// What the bytes are.
    pub label: Shown<'s>,
    /// The bytes, as they are written.
    pub bytes: Shown<'s>,
    /// How many stand on a line where one line does not hold them all.
    pub row: usize,
}

/// `bytes` in the boxes they stand in: one where it fits `w`, else one for each `row` of them.
fn rows<'b, A: Pressed>(ui: &Ui<'_, A>, (bytes, row): (&'b str, usize), w: f32) -> Vec<&'b str> {
    if ui.measure(BODY_M.size, W::M, bytes) + 2.0 * GAP <= w {
        return vec![bytes];
    }
    let mut rows = Vec::new();
    let mut rest = bytes;
    while let Some((at, _)) = rest.match_indices(' ').nth(row.max(1) - 1) {
        rows.push(&rest[..at]);
        rest = &rest[at + 1..];
    }
    rows.push(rest);
    rows
}

/// Draws the label and the bytes in their code box: one box where it fits `w`, else a box for
/// each `row` of them, one under the other. Returns the height.
pub fn draw_bytes<A: Pressed>(
    m: &BytesModel<'_>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let size = BODY_M.size;
    ui.showing(&m.label, |ui| {
        ui.showing(&m.bytes, |ui| {
            let bytes = m.bytes.as_str();
            let label = ui.wrap_as((x, y, w), BODY_S, Role::OnSurfaceVariant, m.label.as_str());
            let top = label + GAP_SMALL;
            let h = height_at(ui, size);
            let mut used = top;
            for row in rows(ui, (bytes, m.row), w) {
                code_box(ui, (x, y + used), size, row);
                used += h + GAP_SMALL;
            }
            used - GAP_SMALL
        })
    })
}

/// The height of a code box at `size`.
pub fn height_at<A: Pressed>(ui: &Ui<'_, A>, size: f32) -> f32 {
    ui.line(size, W::M) + 2.0 * GAP_SMALL
}

/// The box alone, its top left at (x, y), `size` high text, padded by tokens and with no quotes.
/// Returns its width.
pub fn code_box<A: Pressed>(ui: &mut Ui<'_, A>, (x, y): (f32, f32), size: f32, text: &str) -> f32 {
    let width = ui.measure(size, W::M, text) + 2.0 * GAP;
    let h = height_at(ui, size);
    ui.fill(x, y, width, h, RADIUS_SMALL, Role::SurfaceContainerHighest);
    ui.text_mid(x + GAP, y, h, size, W::M, Role::OnSurface, text);
    width
}

/// Draws the lead and the code in its box, the box on the next line where it does not fit
/// beside the lead in `w`. Returns the height.
pub fn draw<A: Pressed>(
    m: &CodeBoxModel<'_>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let size = match m.size {
        Size::Body => BODY_M.size,
        Size::Small => BODY_S.size,
    };
    ui.showing(&m.lead, |ui| {
        ui.showing(&m.code, |ui| {
            let (lead, code) = (m.lead.as_str(), m.code.as_str());
            let h = height_at(ui, size);
            if lead.is_empty() {
                code_box(ui, (x, y), size, code);
                return h;
            }
            let lead_w = ui.measure(size, W::R, lead);
            let box_w = ui.measure(size, W::M, code) + 2.0 * GAP;
            if lead_w + GAP + box_w <= w {
                ui.text_mid(x, y, h, size, W::R, Role::OnSurfaceVariant, lead);
                code_box(ui, (x + lead_w + GAP, y), size, code);
                return h;
            }
            let lead_h = ui.wrap(x, y, w, size, W::R, Role::OnSurfaceVariant, lead);
            code_box(ui, (x, y + lead_h + GAP_SMALL), size, code);
            lead_h + GAP_SMALL + h
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas};
    use faraday_atoms::{MotionStore, Theme};

    /// Invariant: Bytes that fit the width stand in one box; where they do not, they break after the count given and nowhere else, so no byte is cut and none is left out.
    /// Regression: A paperkey's 22 bytes broke wherever the panel ended, so they could not be laid beside the paper's line.
    /// Owner: kit
    #[test]
    fn bytes_break_after_their_count_alone() {
        const BYTES: &str = "00 04 A1 B2 C3 D4 E5 F6";
        let mut c = canvas(600);
        let mut store = MotionStore::new();
        let pointer = at_rest(None);
        let ui: Ui<'_, P> = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
        let whole = ui.measure(BODY_M.size, W::M, BYTES) + 2.0 * GAP;
        assert_eq!(rows(&ui, (BYTES, 4), whole), [BYTES]);
        let broken = rows(&ui, (BYTES, 4), whole - 1.0);
        assert_eq!(broken, ["00 04 A1 B2", "C3 D4 E5 F6"]);
        assert_eq!(rows(&ui, (BYTES, 5), whole / 2.0).join(" "), BYTES);
    }
}
