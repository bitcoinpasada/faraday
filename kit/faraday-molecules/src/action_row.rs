//! The action row molecule: Material 3's two-line list item with a text button as its trailing
//! element (09 §3.2). The Randomness row above a press that draws the system's randomness is one
//! (`docs/OWN-RANDOMNESS.md` §8.2).

use faraday_atoms::button::{ButtonModel, Look};
use faraday_atoms::{Pressed, Shown, Ui};
use faraday_tokens::dims::{BODY_L, BODY_M, BUTTON_H, GAP, LIST_2, LIST_PAD_V};
use faraday_tokens::palette::Role;

/// A list item that takes no press itself: a headline, its supporting text, and one action at
/// its end.
pub struct ActionRowModel<'s, A> {
    /// What the row is about: Material's body large.
    pub headline: Shown<'s>,
    /// The state it reads: Material's body medium, wrapped, never cut.
    pub supporting: Shown<'s>,
    /// The one action, at the row's end.
    pub action: ButtonModel<'s, A>,
}

/// Draws the row from (x, y), `w` wide. Where the headline does not fit on a line beside the
/// button, the headline and the supporting text take the width and the button stands under them.
/// Returns its height.
pub fn draw<A: Pressed>(
    m: &ActionRowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    ui.showing(&m.headline, |ui| {
        ui.showing(&m.supporting, |ui| {
            let (head, sup) = (m.headline.as_str(), m.supporting.as_str());
            let bw = ui
                .button_width(m.action.label.as_str(), Look::from(m.action.style))
                .min(w);
            let bh = ui.button_height(BUTTON_H);
            let line = ui.line_as(BODY_L);
            let beside = (w - bw - GAP).max(0.0);
            let under = ui.measure_as(BODY_L, head) > beside;
            let tw = if under { w } else { beside };
            let text = line + ui.wrap_height_as(BODY_M, sup, tw);
            let (top, button, h) = if under {
                let button = LIST_PAD_V + text + LIST_PAD_V;
                (LIST_PAD_V, button, button + bh + LIST_PAD_V)
            } else {
                let h = (text + 2.0 * LIST_PAD_V).max(LIST_2);
                ((h - text) / 2.0, (h - bh) / 2.0, h)
            };
            let name = ui.fit_as(BODY_L, head, tw);
            ui.text_mid_as((x, y + top, line), BODY_L, Role::OnSurface, &name);
            ui.wrap_as((x, y + top + line, tw), BODY_M, Role::OnSurfaceVariant, sup);
            let at = (x + w - bw, y + button, Some(bw), bh);
            faraday_atoms::button::draw(&m.action, ui, at);
            h
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::button::Style;
    use faraday_atoms::ui::testing::{P, at_rest, canvas};
    use faraday_atoms::{MotionStore, Offered, Theme};
    use faraday_draw::canvas::InkKind;

    /// Invariant: An action row shows its headline and its whole supporting text and takes one press, its button's, on a narrow column as on a wide one; the button never covers the text.
    /// Regression: On a narrow sheet the status beside Add randomness is cut or runs under the button, or a press on the row's text opens the page.
    /// Owner: kit
    #[test]
    fn an_action_row_shows_its_text_whole_beside_or_over_its_one_button() {
        const SUP: &str = "System: getrandom(2) · your own: 99 dice rolls, 12 coin flips";
        for w in [140.0, 300.0, 560.0] {
            let mut c = canvas(160);
            let mut store = MotionStore::new();
            let pointer = at_rest(None);
            let mut ui: Ui<'_, P> =
                Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
            let m = ActionRowModel {
                headline: Shown::plain("Randomness"),
                supporting: Shown::plain(SUP),
                action: ButtonModel::new(
                    Shown::plain("Add randomness"),
                    Style::Text,
                    Offered::Yes(P(1)),
                ),
            };
            let h = draw(&m, &mut ui, (16.0, 16.0, w));
            let hits = ui.finish().hits;
            assert_eq!(hits.len(), 1, "{w}: one press");
            let hit = hits[0].rect;
            let mut said = Vec::new();
            for ink in c.ink() {
                if let InkKind::Text { text, .. } = &ink.kind
                    && text != "Add randomness"
                {
                    said.push(text.as_str().trim().to_owned());
                    let r = ink.rect;
                    assert!(
                        r.x + r.w <= hit.x || r.y + r.h <= hit.y + 4,
                        "{w}: {text:?} at {r:?} under the button at {hit:?}"
                    );
                    assert!((r.y + r.h) as f32 <= 16.0 + h + 1.0, "{w}: {text:?}");
                }
            }
            assert_eq!(said.join(" "), format!("Randomness {SUP}"), "{w}");
        }
    }
}
