//! The signatures box: how many of the signatures a wallet needs are there, as pips, and the line
//! that says what is left. A wallet's card ends in it ([`draw_here`]: the keys here), and Sign a
//! transaction's pane keeps it under its facts or at its foot ([`draw`]: the signatures in).

use faraday_atoms::button::Look;
use faraday_atoms::{Offered, Pressed, Shown, Ui};
use faraday_tokens::dims::{
    BODY_M, BODY_S, BUTTON_H, GAP, GAP_SMALL, LABEL_L, PAD, RADIUS, SIGNATURES_LINE_H,
    SIGNATURES_LINE_INSETS, TOUCH,
};
use faraday_tokens::palette::Role;

use crate::chart::Tone;

/// What the signatures box ends in.
pub enum Signing<'s, A> {
    /// Enough keys are here: a status tag.
    Can {
        /// The words of the status tag.
        tag: Shown<'s>,
        /// The tone the tag is drawn in.
        status: Tone,
    },
    /// Short: the button that scans a key.
    Short {
        /// The text shown.
        label: Shown<'s>,
        /// Whether the press is offered, and how it shows.
        offered: Offered<A>,
    },
}

/// The signatures the keys here can make: pips for the quorum, the count line, then `Signing`.
pub struct Signatures<'s, A> {
    /// How many keys the wallet needs to sign.
    pub needed: usize,
    /// How many of those keys are here.
    pub here: usize,
    /// The line of text.
    pub line: Shown<'s>,
    /// What the box ends in: a status tag or a button.
    pub signing: Signing<'s, A>,
}

/// The box of a transaction being signed.
pub struct SignaturesModel<'s> {
    /// What is counted.
    pub label: Shown<'s>,
    /// The count in words, "1 of 2".
    pub count: Shown<'s>,
    /// How many signatures are needed.
    pub needed: usize,
    /// How many of them are in.
    pub signed: usize,
    /// What is left to do.
    pub line: Shown<'s>,
    /// Nothing is left: the line is in the good tone, else in the warning tone.
    pub done: bool,
}

/// The box itself, `h` tall, under what stands in it.
fn frame<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32), h: f32) {
    ui.fill(x, y, w, h, RADIUS, Role::SurfaceContainerHighest);
    ui.stroke(x, y, w, h, RADIUS, Role::OutlineVariant);
}

/// Draws the box from (x, y), `w` wide: what is counted, the pips and the count on one line, and
/// the line under them. Pips with no room beside the words are left out. Returns its height.
pub fn draw<A: Pressed>(
    m: &SignaturesModel<'_>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    use faraday_tokens::dims::{PIP_GAP, PIP_H, PIP_W};
    let inner = w - 2.0 * PAD;
    let head = ui.line_as(LABEL_L).max(ui.line_as(BODY_S));
    let laid = ui.wrapped_as(BODY_M, m.line.as_str(), inner);
    let h = 2.0 * PAD + head + GAP_SMALL + laid.h;
    frame(ui, (x, y, w), h);
    let row = y + PAD;
    ui.showing(&m.label, |ui| {
        let at = (x + PAD, row, head);
        ui.text_mid_as(at, BODY_S, Role::OnSurfaceVariant, m.label.as_str());
    });
    let count_w = ui.measure_as(LABEL_L, m.count.as_str());
    let count_x = x + w - PAD - count_w;
    ui.showing(&m.count, |ui| {
        let at = (count_x, row, head);
        ui.text_mid_as(at, LABEL_L, Role::OnSurface, m.count.as_str());
    });
    let pips_w = m.needed as f32 * (PIP_W + PIP_GAP) - PIP_GAP;
    let label_w = ui.measure_as(BODY_S, m.label.as_str());
    if label_w + pips_w + count_w + 2.0 * GAP <= inner {
        let at = (count_x - GAP - pips_w, row + (head - PIP_H) / 2.0);
        ui.pips(at.0, at.1, m.needed, m.signed);
    }
    let tone = if m.done { Role::Ok } else { Role::Warning };
    ui.showing(&m.line, |ui| {
        ui.draw_wrapped((x + PAD, row + head + GAP_SMALL), tone, &laid);
    });
    h
}

/// Draws a wallet card's box from (x, y), `w` wide: the pips of the keys here, the count line and
/// what the box ends in. Returns its height.
pub(crate) fn draw_here<A: Pressed>(
    s: &Signatures<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, cy, w): (f32, f32, f32),
) -> f32 {
    let box_h = PAD
        + TOUCH
        + match &s.signing {
            Signing::Can { .. } => TOUCH / 2.0,
            Signing::Short { .. } => BUTTON_H + GAP,
        };
    frame(ui, (x, cy, w), box_h);
    let pw = ui.pips(x + PAD, cy + PAD, s.needed, s.here);
    ui.showing(&s.line, |ui| {
        let line = ui.fit_as(LABEL_L, s.line.as_str(), w - pw - SIGNATURES_LINE_INSETS);
        ui.text_mid_as(
            (x + PAD + GAP + pw, cy + GAP_SMALL, SIGNATURES_LINE_H),
            LABEL_L,
            Role::OnSurface,
            &line,
        );
    });
    match &s.signing {
        Signing::Can { tag, status } => {
            ui.showing(tag, |ui| {
                ui.tag(x + PAD, cy + TOUCH, tag.as_str(), status.chip())
            });
        }
        Signing::Short { label, offered } => {
            ui.offered(offered, |ui, press, dimmed| {
                if let Some(a) = press {
                    let look = if dimmed {
                        Look::Disabled
                    } else {
                        Look::Primary
                    };
                    ui.button(
                        x + GAP,
                        cy + TOUCH,
                        Some(w - 2.0 * GAP),
                        BUTTON_H,
                        label.as_str(),
                        look,
                        a,
                    );
                }
            });
        }
    }
    box_h
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame, ink_look_at, ink_text_at};
    use faraday_draw::canvas::InkKind;

    /// Invariant: A transaction's signatures box says what is counted, how many are in and the whole of what is left, over as many lines as its width needs and inside the height it takes; what is left is in another tone once nothing is.
    /// Regression: The line is cut to the box's width or runs out under its foot, so a person does not read that a cosigner still has to sign, or it reads as done while signatures are missing.
    /// Owner: kit
    #[test]
    fn the_box_says_the_whole_of_what_is_left() {
        let line = "Sign here, then collect 2 more signatures from the other cosigners";
        let drawn = |width: f32, done: bool| {
            let m = SignaturesModel {
                label: Shown::plain("Signatures"),
                count: Shown::plain("1 of 3"),
                needed: 3,
                signed: 1,
                line: Shown::plain(line),
                done,
            };
            let mut cv = canvas(160);
            let mut h = 0.0;
            frame(&mut cv, &at_rest(None), |ui| {
                h = draw(&m, ui, (0.0, 0.0, width));
            });
            assert!(ink_text_at(&cv, "Signatures").is_some(), "{width}");
            assert!(ink_text_at(&cv, "1 of 3").is_some(), "{width}");
            let mut said: Vec<String> = Vec::new();
            for i in cv.ink() {
                let InkKind::Text { text, cut, .. } = &i.kind else {
                    continue;
                };
                assert!(!cut, "{width}: {text:?} is cut");
                assert!((i.rect.y + i.rect.h) as f32 <= h, "{width}: {text:?}");
                if !["Signatures", "1 of 3"].contains(&text.as_str()) {
                    said.push(text.trim().to_owned());
                }
            }
            assert_eq!(said.join(" "), line, "{width}");
            let tone = ink_look_at(&cv, &said[0]).map(|(_, tone)| tone);
            (said.len(), h, tone)
        };
        let (wide, low, _) = drawn(600.0, false);
        let (narrow, high, left) = drawn(200.0, false);
        assert!(wide < narrow && low < high);
        assert_ne!(left, drawn(200.0, true).2);
    }
}
