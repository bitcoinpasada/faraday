//! The fields of several lines: the text typed wrapped onto as many lines as it needs, the box
//! growing with them (TEXT-CURSOR §3). One that holds an address shows it in groups of four and
//! breaks at a group's end (WORKSPACE §18). The grouping is `shown::grouped`'s: a space after every
//! fourth character, never typed, never held; the caret, a selection and a press count the
//! characters typed. One that holds a line copied from paper shows it as typed, in the mono face,
//! and breaks at its own spaces.

use faraday_draw::fonts::SizedFace;
use faraday_draw::text;
use faraday_tokens::palette::Role;

use crate::Pressed;
use crate::field::{FIELD_TEXT, FieldAt, FieldModel, KeyFn, SELECTION_INK};
use crate::ui::{Ui, W};
use faraday_draw::Rect;
use faraday_tokens::dims::FIELD_PAD;

/// The characters a group holds.
const GROUP: usize = 4;

/// One drawn line: the characters `from..to` of the text.
struct Row {
    from: usize,
    to: usize,
}

/// The rows the characters wrap onto in `room`, breaking only between groups, given each
/// character's advance in 1/64 px and the space's, and what `room` is in the same unit.
fn rows(advance: &[u32], space: u32, room: u32) -> Vec<Row> {
    let n = advance.len();
    let mut out = Vec::new();
    let (mut from, mut used) = (0usize, 0u32);
    let mut s = 0;
    while s < n {
        let e = (s + GROUP).min(n);
        let gw: u32 = advance[s..e].iter().sum();
        if s > from && used + space + gw > room {
            out.push(Row { from, to: s });
            (from, used) = (s, gw);
        } else {
            used += if s > from { space + gw } else { gw };
        }
        s = e;
    }
    out.push(Row { from, to: n });
    out
}

/// The rows `text` wraps onto in `room` pixels as any text wraps: at its spaces, a run wider than
/// the room between its characters. The spaces a row breaks at end that row, so every character
/// is on one.
fn rows_at_spaces(face: &SizedFace, text: &str, room: i32) -> Vec<Row> {
    let lines = text::wrap(face, text, room);
    let starts = lines.iter().skip(1).map(|&(at, _)| at);
    let mut out = Vec::with_capacity(lines.len());
    let (mut from, mut byte) = (0, 0);
    for at in starts.chain([text.len()]) {
        let to = from + text[byte..at].chars().count();
        out.push(Row { from, to });
        (from, byte) = (to, at);
    }
    out
}

/// How a field of several lines shows and breaks what is typed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Breaks {
    /// In groups of four, between them.
    Groups,
    /// As typed, in the mono face, at its spaces.
    Spaces,
}

impl Breaks {
    /// A space not typed is drawn before the character at `i`, inside a row.
    fn gap_before(self, i: usize) -> bool {
        self == Breaks::Groups && i.is_multiple_of(GROUP)
    }
}

impl<A: Pressed> Ui<'_, A> {
    /// The grouped, wrapping address field with its label's top-left at (x, y), `w` wide: what
    /// [`crate::field::draw`] does for one line, for as many as the text needs. Returns the
    /// height it takes.
    pub fn address_field(&mut self, m: &FieldModel<'_, A>, at: (f32, f32, f32)) -> f32 {
        self.lines_field(m, at, Breaks::Groups)
    }

    /// The field that wraps what is typed at its spaces, in the mono face, with its label's
    /// top-left at (x, y), `w` wide. Returns the height it takes. One that takes no press is
    /// drawn as [`crate::field::draw`] draws it.
    pub fn wrapped_field(&mut self, m: &FieldModel<'_, A>, at: (f32, f32, f32)) -> f32 {
        if !matches!(m.offered, crate::offered::Offered::Yes(_)) {
            return crate::field::draw(m, self, at);
        }
        self.lines_field(m, at, Breaks::Spaces)
    }

    /// A field of as many lines as `breaks` makes of its text.
    fn lines_field(
        &mut self,
        m: &FieldModel<'_, A>,
        (x, y, w): (f32, f32, f32),
        breaks: Breaks,
    ) -> f32 {
        let focused = self.live_focus(m.focused, &m.offered);
        let mut top = y;
        if let Some(label) = &m.label {
            top += self.field_label(x, top, label.as_str());
        }
        let error = m.error.as_ref().map(crate::Shown::as_str);
        let text = m.text.as_str();
        let chars: Vec<char> = text.chars().collect();
        let n = chars.len();
        let weight = match breaks {
            Breaks::Groups => W::R,
            Breaks::Spaces => W::M,
        };
        let face = self.face(FIELD_TEXT.size, weight);
        let advance: Vec<u32> = chars.iter().map(|c| face.advance_64(*c)).collect();
        let space = face.advance_64(' ');
        let room = w - 2.0 * FIELD_PAD;
        let rows = match breaks {
            Breaks::Groups => rows(&advance, space, ((room * self.f).max(0.0) as u32) << 6),
            Breaks::Spaces => rows_at_spaces(&face, text, self.px(room)),
        };
        let lh = self.line_as(FIELD_TEXT);
        let fh = self.field_h();
        let pad = ((fh - lh) / 2.0).max(0.0);
        let box_h = fh.max(2.0 * pad + rows.len() as f32 * lh);
        let height = self.field_box_sized((x, top, w), box_h, (focused, false), error);
        let (edit_first, host) = match m.edit {
            Some(e) => (
                e.first,
                crate::field::Edit {
                    field: None,
                    caret: e.caret,
                    anchor: e.anchor,
                },
            ),
            None if focused => (0, self.edit.clone()),
            None => (0, crate::field::Edit::default()),
        };
        let edit = if focused { host } else { Default::default() };
        let (caret, selected) = (edit.caret_in(n), edit.selected(n));
        let f = self.f;
        let px = move |v: u32| text::px_from_64(v) as f32 / f;
        // Each character's edge in its row, from the row's left: past the space after a
        // group's end, as the characters are drawn.
        let edges = |r: &Row| -> Vec<f32> {
            let mut pen = 0u32;
            let mut out = Vec::with_capacity(r.to - r.from + 1);
            out.push(px(pen));
            for (i, a) in advance[r.from..r.to]
                .iter()
                .enumerate()
                .map(|(k, a)| (r.from + k, a))
            {
                pen += a;
                if i + 1 < r.to && breaks.gap_before(i + 1) {
                    pen += space;
                }
                out.push(px(pen));
            }
            out
        };
        let line_of = |r: &Row| -> String {
            let mut s = String::with_capacity(r.to - r.from + r.to / GROUP);
            for (i, c) in chars[r.from..r.to]
                .iter()
                .enumerate()
                .map(|(k, c)| (r.from + k, c))
            {
                if i > r.from && breaks.gap_before(i) {
                    s.push(' ');
                }
                s.push(*c);
            }
            s
        };
        // The row the caret stands in: a place where a row ends and the next begins is the next
        // row's start, the end of the text the end of the last.
        let caret_row = rows
            .iter()
            .position(|r| caret >= r.from && caret < r.to)
            .unwrap_or(rows.len() - 1);
        let (px_x, ink) = (x + FIELD_PAD, Role::OnSurface);
        let before = self.fields.len();
        let action = match &m.offered {
            crate::offered::Offered::Yes(a) | crate::offered::Offered::Refused(a, _) => {
                Some(a.clone())
            }
            crate::offered::Offered::No => None,
        };
        let Some(action) = action else {
            return top - y + height;
        };
        self.showing(&m.text, |ui| {
            ui.hit_drawn(x, top, w, box_h, action.clone());
            if focused {
                ui.note_focus(x, top, w, box_h);
            }
            for (k, r) in rows.iter().enumerate() {
                let ly = top + pad + k as f32 * lh;
                let e = edges(r);
                let band = selected.and_then(|(lo, hi)| {
                    let (lo, hi) = (lo.clamp(r.from, r.to), hi.clamp(r.from, r.to));
                    (hi > lo).then(|| {
                        ui.selected_band(
                            px_x + e[lo - r.from],
                            ly,
                            lh,
                            e[hi - r.from] - e[lo - r.from],
                        )
                    })
                });
                let line = line_of(r);
                match band {
                    Some(b) => {
                        let row = ui.rect(px_x - lh, ly, room + 2.0 * lh, lh);
                        let before_b = Rect::new(row.x, row.y, (b.x - row.x).max(0), row.h);
                        let after =
                            Rect::new(b.right(), row.y, (row.right() - b.right()).max(0), row.h);
                        for (clip, paint) in [
                            (before_b, ink.paint()),
                            (after, ink.paint()),
                            (Rect::new(b.x, row.y, b.w, row.h), SELECTION_INK.paint()),
                        ] {
                            if clip.w > 0 {
                                ui.c.push_clip(clip);
                                ui.text_mid(px_x, ly, lh, FIELD_TEXT.size, weight, paint, &line);
                                ui.c.pop_clip();
                            }
                        }
                    }
                    None => {
                        ui.text_mid(px_x, ly, lh, FIELD_TEXT.size, weight, ink, &line);
                    }
                }
                if focused && selected.is_none() && k == caret_row {
                    use faraday_tokens::dims::{CARET_MIN, CARET_OVER};
                    let ch = (FIELD_TEXT.size + CARET_OVER).max(CARET_MIN);
                    // At a group's end inside the row, right after its last character.
                    let mid = caret > r.from && caret < r.to && breaks.gap_before(caret);
                    let gap = if mid { px(space) } else { 0.0 };
                    let cx = px_x + e[caret - r.from] - gap;
                    ui.caret(cx + 1.0, ly + (lh - ch) / 2.0, ch);
                }
                let (top_px, bottom_px) = {
                    let band = ui.rect(px_x, ly, 0.0, lh);
                    (band.y, band.y + band.h)
                };
                let edges_px = e.iter().map(|v| ui.px(px_x + v + ui.ox)).collect();
                ui.fields.push(FieldAt {
                    action: action.clone(),
                    first: r.from + edit_first,
                    edges: edges_px,
                    band: Some((top_px, bottom_px)),
                    keys: KeyFn::root(crate::Typing::Private),
                    reach: None,
                    caret: (focused && k == caret_row).then(|| caret - r.from),
                });
            }
            for f in &mut ui.fields[before..] {
                f.keys = m.keys.clone();
            }
            if focused {
                ui.focus_keys = Some(m.keys.clone());
                ui.focus_action = Some(action);
            }
        });
        top - y + height
    }
}

#[cfg(test)]
mod tests {
    use super::{rows, rows_at_spaces};

    /// Invariant: Characters wrap onto rows only between groups of four: a group is never split across rows, each row but the last holds whole groups, and every character lands on exactly one row.
    /// Regression: A group is cut mid-way at a row's end, or a character is dropped or drawn twice at a wrap.
    /// Owner: kit
    #[test]
    fn rows_break_only_between_groups() {
        let advance = vec![10u32; 18];
        let rs = rows(&advance, 5, 10 * 8 + 5 + 1);
        let spans: Vec<_> = rs.iter().map(|r| (r.from, r.to)).collect();
        assert_eq!(spans, vec![(0, 8), (8, 16), (16, 18)]);
        assert_eq!(rows(&[], 5, 100).len(), 1);
    }

    /// Invariant: Text wraps at its spaces, the space ending the row it breaks; a run wider than the room breaks between its characters; every character is on exactly one row, and no text is one empty row.
    /// Regression: The space at a break is on no row, so the caret and a press are a character off on every row after the first.
    /// Owner: kit
    #[test]
    fn rows_at_spaces_hold_every_character_once() {
        use faraday_draw::{Font, Scale, text};
        let face = Font::mono(16.0).sized(Scale::IDENTITY);
        let spans = |s: &str, of: &str| -> Vec<(usize, usize)> {
            let room = text::width(&face, of);
            let rows = rows_at_spaces(&face, s, room);
            rows.iter().map(|r| (r.from, r.to)).collect()
        };
        assert_eq!(
            spans("00 04 A1 B2 C3", "00 04"),
            [(0, 6), (6, 12), (12, 14)]
        );
        assert_eq!(spans("0004A1", "0004"), [(0, 4), (4, 6)]);
        assert_eq!(spans("00 ", "00 04"), [(0, 3)]);
        assert_eq!(spans("", "00"), [(0, 0)]);
    }
}
