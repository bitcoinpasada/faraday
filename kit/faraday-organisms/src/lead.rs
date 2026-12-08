//! Home's lead on the one-column Homes (`docs/HOME.md` §2): the job Home leads with as one row,
//! in the secondary container, the job's icon, its line and a chevron at its end, the whole row
//! the press, the page's full width. A job that cannot be done yet stands in the warning
//! container with its press refused and the reason as a second line. The page declares the model
//! ([`LeadModel`], through `Block::Lead`); the menu page places it.

use faraday_atoms::hits::Shape;
use faraday_atoms::{Glyph, Offered, Pressed, Shown, Ui};
use faraday_tokens::dims::{
    BODY_L, BODY_M, GAP, GAP_SMALL, HOME_LEAD_ROW_H, ICON_SMALL, LIST_2, LIST_PAD, NAV_ICON,
    SHAPE_L,
};
use faraday_tokens::palette::Role;

/// The lead: the job's icon, its line, and what the one gate offers of its press.
pub struct LeadModel<'s, A> {
    /// The job's icon.
    pub icon: Glyph,
    /// The job's line.
    pub line: Shown<'s>,
    /// What a press does: `Refused` is a job that cannot be done yet.
    pub offered: Offered<A>,
    /// Why the job cannot be done yet (the second line, in the warning tone); empty for none.
    /// Drawn only while the press is refused.
    pub why: Shown<'s>,
}

impl<A> LeadModel<'_, A> {
    /// Whether the job cannot be done yet: its press is refused or not offered.
    fn waiting(&self) -> bool {
        !matches!(self.offered, Offered::Yes(_))
    }
}

/// The height the lead takes: one row, or two lines where it says why it waits.
pub fn height<A>(m: &LeadModel<'_, A>) -> f32 {
    if m.waiting() && !m.why.as_str().is_empty() {
        LIST_2
    } else {
        HOME_LEAD_ROW_H
    }
}

/// Draws the lead from (x, y), `w` wide. Returns its height.
pub fn draw<A: Pressed>(
    m: &LeadModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let h = height(m);
    let (bg, fg) = if m.waiting() {
        (Role::WarningContainer, Role::OnWarningContainer)
    } else {
        (Role::SecondaryContainer, Role::OnSecondaryContainer)
    };
    ui.fill(x, y, w, h, SHAPE_L, bg);
    ui.offered(&m.offered, |ui, press, _| {
        if let Some(action) = press {
            ui.press(Shape::new(x, y, w, h, SHAPE_L), fg.paint(), action);
        }
    });
    ui.icon(
        x + LIST_PAD,
        y + (h - ICON_SMALL) / 2.0,
        ICON_SMALL,
        m.icon,
        NAV_ICON + GAP_SMALL,
        fg,
    );
    let tx = x + LIST_PAD + ICON_SMALL + GAP;
    let room = (x + w - LIST_PAD - ICON_SMALL - GAP - tx).max(0.0);
    ui.row_chevron(x + w - LIST_PAD, y, h, fg);
    let (line, sub) = (ui.line_as(BODY_L), ui.line_as(BODY_M));
    let why = m.waiting() && !m.why.as_str().is_empty();
    let top = if why {
        y + (h - line - sub) / 2.0
    } else {
        y + (h - line) / 2.0
    };
    ui.showing(&m.line, |ui| {
        let text = ui.fit_as(BODY_L, m.line.as_str(), room);
        ui.text_mid_as((tx, top, line), BODY_L, fg, &text);
    });
    if why {
        ui.showing(&m.why, |ui| {
            let text = ui.fit_as(BODY_M, m.why.as_str(), room);
            ui.text_mid_as((tx, top + line, sub), BODY_M, Role::Warning, &text);
        });
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};
    use faraday_atoms::{Drawn, Icon};

    fn lead(offered: Offered<P>, why: &'static str) -> LeadModel<'static, P> {
        LeadModel {
            icon: Icon::Wallet.into(),
            line: Shown::plain("Make a new wallet"),
            offered,
            why: Shown::plain(why),
        }
    }

    fn drawn(m: &LeadModel<'static, P>) -> (f32, Vec<u8>) {
        let mut c = canvas(160);
        let mut h = 0.0;
        let out = frame(&mut c, &at_rest(None), |ui| {
            h = draw(m, ui, (0.0, 0.0, 400.0));
        });
        (h, out.hits.iter().map(|hit| hit.press.0).collect())
    }

    /// Invariant: The lead is one row that is wholly the press while its job can be done, and a refused job stands taller with its reason and still answers a press (the refusal's note).
    /// Regression: The lead drawn with a button or a second line while its job is open, or a refused job that takes no press so nothing says why.
    /// Owner: kit
    #[test]
    fn the_lead_is_one_pressed_row_and_a_refused_job_says_why() {
        let (open, presses) = drawn(&lead(Offered::Yes(P(1)), "Pull the stick to unlock"));
        assert_eq!(presses, [1]);
        let (waits, presses) = drawn(&lead(
            Offered::Refused(P(2), Drawn::Dimmed),
            "Pull the stick to unlock",
        ));
        assert!(waits > open);
        assert_eq!(presses, [2]);
    }
}
