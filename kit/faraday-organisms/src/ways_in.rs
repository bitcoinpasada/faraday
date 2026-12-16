//! The ways-in organism (09 §3.3): a key form's ways in (`docs/KEY-FORMS.md` §4.1). The forms
//! shown first as buttons in rows, and Other forms: one text button with a chevron that opens
//! its rows in place, or as a sheet on a small panel (the sheet is the page's).

use faraday_atoms::button::Look;
use faraday_atoms::{Drawn, Icon, Offered, Pressed, Shown, Ui};
use faraday_tokens::dims::{
    BUTTON_H, BUTTON_PAD, DISCLOSE_GLYPH, DISCLOSE_ICON_Y, GAP, GAP_SMALL, ICON_GLYPH_SMALL,
    LABEL_L, TOUCH,
};
use faraday_tokens::palette::Role;

/// One way in: its words, how its button looks (the form shown chosen is selected) and what a
/// press does.
pub struct WayModel<'s, A> {
    /// The text shown.
    pub label: Shown<'s>,
    /// How it looks.
    pub look: Look,
    /// What a press sends.
    pub press: A,
    /// The way is refused now, and how it is drawn: a press still sends, and is answered with the
    /// refusal.
    pub refused: Option<Drawn>,
}

/// The ways in of one opener.
pub struct WaysInModel<'s, A> {
    /// The forms shown first.
    pub first: Vec<WayModel<'s, A>>,
    /// The forms under Other forms: the ones the opener takes and does not show first.
    pub others: Vec<WayModel<'s, A>>,
    /// Other forms' own words.
    pub other_label: Shown<'s>,
    /// Other forms is open in place: its rows stand where its button was.
    pub other_open: bool,
    /// Other forms is a sheet on every panel: it never opens in place.
    pub sheet_only: bool,
    /// The press that opens Other forms.
    pub open_others: A,
}

impl<'s, A> WaysInModel<'s, A> {
    /// The first way leads the card: filled in primary.
    #[must_use]
    pub fn led(mut self) -> Self {
        if let Some(way) = self.first.first_mut() {
            way.look = Look::Primary;
        }
        self
    }

    /// Every way refused, drawn as `drawn` says, and Other forms not drawn: its rows would be
    /// refused as these are.
    #[must_use]
    pub fn refused(mut self, drawn: Drawn) -> Self {
        for way in &mut self.first {
            way.refused = Some(drawn);
        }
        self.others.clear();
        self
    }

    /// The same ways, each press carried by `lift` (a flow's pick carries the part's presses in
    /// its own).
    #[must_use]
    pub fn map<B>(self, lift: impl Fn(A) -> B) -> WaysInModel<'s, B> {
        let way = |w: WayModel<'s, A>| WayModel {
            label: w.label,
            look: w.look,
            press: lift(w.press),
            refused: w.refused,
        };
        WaysInModel {
            first: self.first.into_iter().map(way).collect(),
            others: self.others.into_iter().map(way).collect(),
            other_label: self.other_label,
            other_open: self.other_open,
            sheet_only: self.sheet_only,
            open_others: lift(self.open_others),
        }
    }
}

/// Buttons [`BUTTON_H`] tall laid left to right, wrapping to a new row at the width. Returns the
/// height they took, a row being a button and the gap under it.
fn rows<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    items: &[WayModel<'_, A>],
) -> f32 {
    // As tall as larger text needs (`docs/TEXT-SIZE.md` §5).
    let bh = ui.button_height(BUTTON_H);
    let pitch = (bh + GAP).max(ui.touch);
    let (mut bx, mut by) = (x, y);
    for it in items {
        ui.showing(&it.label, |ui| {
            let look = match it.refused {
                Some(Drawn::Dimmed) => Look::Disabled,
                Some(Drawn::AsUsual) | None => it.look,
            };
            let offered = match it.refused {
                Some(drawn) => Offered::Refused(it.press.clone(), drawn),
                None => Offered::Yes(it.press.clone()),
            };
            // No wider than the row; a long label is cut.
            let bw = ui.button_width(it.label.as_str(), look).min(w);
            let label = ui.fit_as(
                LABEL_L,
                it.label.as_str(),
                bw - ui.button_width("", look) + BUTTON_PAD,
            );
            if bx > x && bx + bw > x + w {
                bx = x;
                by += pitch;
            }
            bx += GAP
                + ui.offered(&offered, |ui, press, _| {
                    let Some(press) = press else {
                        return 0.0;
                    };
                    if look == Look::Ghost && bx == x {
                        // A text button on its own at the row's start: its label on the edge.
                        ui.text_button(bx, by, &label, look, press)
                    } else {
                        ui.button(bx, by, Some(bw), bh, &label, look, press)
                    }
                });
        });
    }
    by - y + pitch
}

/// Other forms of a screen that shows its ways as rows of its own: the text button with its
/// chevron, or, once opened, its rows in place. Returns the height.
fn other_control<A: Pressed>(
    m: &WaysInModel<'_, A>,
    ui: &mut Ui<'_, A>,
    at: (f32, f32, f32),
) -> f32 {
    let (x, y, _) = at;
    if m.other_open && !m.sheet_only {
        return rows(ui, at, &m.others);
    }
    let lw = ui.showing(&m.other_label, |ui| {
        ui.button(
            x,
            y,
            None,
            TOUCH,
            m.other_label.as_str(),
            Look::Ghost,
            m.open_others.clone(),
        )
    });
    ui.icon(
        x + lw + GAP_SMALL,
        y + DISCLOSE_ICON_Y,
        ICON_GLYPH_SMALL,
        Icon::ChevronRight,
        DISCLOSE_GLYPH,
        Role::OnSurfaceVariant,
    );
    TOUCH + GAP_SMALL
}

/// Draws the forms shown first, then Other forms: its text button with its chevron, or, once
/// opened, its rows. With no other form there is no Other forms; with no form shown first the
/// other forms are the list, drawn as rows with no Other forms above them (a sheet-only opener
/// keeps its button). Returns the height.
pub fn draw<A: Pressed>(
    m: &WaysInModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    if m.first.is_empty() && !m.sheet_only && !m.others.is_empty() {
        return rows(ui, (x, y, w), &m.others);
    }
    let cy = y + rows(ui, (x, y, w), &m.first);
    if m.others.is_empty() {
        return cy - y;
    }
    cy + other_control(m, ui, (x, cy, w)) + if m.other_open { GAP_SMALL } else { 0.0 } - y
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};

    fn way(label: &'static str, n: u8) -> WayModel<'static, P> {
        WayModel {
            label: Shown::plain(label),
            look: Look::Secondary,
            press: P(n),
            refused: None,
        }
    }

    /// Invariant: Other forms is one button until it is opened and then its rows stand in its place, each a press; opened on a sheet-only opener it stays one button.
    /// Regression: Other forms opening in a dialog that has no page to hold its rows, or its rows with no press.
    /// Owner: kit
    #[test]
    fn other_forms_opens_in_place_unless_it_is_a_sheet() {
        let model = |open, sheet_only| WaysInModel::<P> {
            first: vec![way("Words", 1)],
            others: vec![way("SeedQR", 2), way("Krux code", 3)],
            other_label: Shown::plain("Other forms"),
            other_open: open,
            sheet_only,
            open_others: P(9),
        };
        let mut hits = Vec::new();
        for (open, sheet_only) in [(false, false), (true, false), (true, true)] {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                draw(&model(open, sheet_only), ui, (0.0, 0.0, 320.0));
            });
            hits.push(out.hits.len());
        }
        // Closed: Words and Other forms. Open in place: Words and the two rows.
        assert_eq!(hits, [2, 3, 2]);
    }

    /// Invariant: With no other form, Other forms is not drawn: only the ways shown first take a press.
    /// Regression: A screen whose other forms are not built shows an Other forms that opens nothing.
    /// Owner: kit
    #[test]
    fn no_other_forms_draws_no_other_forms() {
        let model = WaysInModel::<P> {
            first: vec![way("Words", 1), way("Scan", 2)],
            others: Vec::new(),
            other_label: Shown::plain("Other forms"),
            other_open: false,
            sheet_only: false,
            open_others: P(9),
        };
        let mut c = canvas(160);
        let out = frame(&mut c, &at_rest(None), |ui| {
            draw(&model, ui, (0.0, 0.0, 320.0));
        });
        assert_eq!(out.hits.len(), 2);
    }

    /// Invariant: With no form shown first, the other forms are the list itself: their rows take a press at once, with no Other forms button to open first.
    /// Regression: Check a backup, whose forms are all under Other forms, showing only Other forms and Cancel, with Krux code a press deeper.
    /// Owner: kit
    #[test]
    fn no_first_forms_draws_the_others_as_the_list() {
        let model = |sheet_only| WaysInModel::<P> {
            first: Vec::new(),
            others: vec![way("SeedQR", 2), way("Krux code", 3)],
            other_label: Shown::plain("Other forms"),
            other_open: false,
            sheet_only,
            open_others: P(9),
        };
        let mut hits = Vec::new();
        for sheet_only in [false, true] {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                draw(&model(sheet_only), ui, (0.0, 0.0, 320.0));
            });
            hits.push(out.hits.len());
        }
        assert_eq!(hits, [2, 1]);
    }
}
