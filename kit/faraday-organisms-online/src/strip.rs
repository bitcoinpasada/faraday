//! Faraday Demo's host strip (09 §3.3): the bar along the window's foot with the mode's name,
//! the stick pills, Samples and Size, and the menu one of them has open above it.

use faraday_atoms::button::{self, ButtonModel};
use faraday_atoms::{Pressed, Shown, Ui};
use faraday_tokens::dims::{BODY_S, BUTTON_H, GAP, GAP_SMALL, PAD};
use faraday_tokens::palette::Role;

/// What the strip holds: its head, its controls from the left, and the open menu's rows.
pub struct StripModel<'s, A> {
    /// The mode's name, at the strip's start; empty for none.
    pub head: Shown<'s>,
    /// The controls in the order drawn. A control that opens a menu is `chosen` while it is open;
    /// a stick pill while its stick is in.
    pub controls: Vec<ButtonModel<'s, A>>,
    /// The open menu's rows, drawn in a column above the bar at its end; none while no menu is
    /// open. A row is `chosen` where it is the current choice.
    pub menu: Vec<ButtonModel<'s, A>>,
}

/// Draws the strip along the foot of the frame.
pub fn draw<A: Pressed>(m: &StripModel<'_, A>, ui: &mut Ui<'_, A>) {
    let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
    let bar = ui.button_height(BUTTON_H);
    let y = h - bar - GAP_SMALL;
    let mut x = PAD;
    if !m.head.as_str().is_empty() {
        ui.showing(&m.head, |ui| {
            let cy = y + (bar - ui.line_as(BODY_S)) / 2.0;
            x += ui.text_as(x, cy, BODY_S, Role::OnSurfaceVariant, m.head.as_str()) + GAP;
        });
    }
    for c in &m.controls {
        x += ui.showing(&c.label, |ui| button::draw(c, ui, (x, y, None, bar))) + GAP_SMALL;
    }
    // The menu opens up from the bar, at the strip's end, one row above the next.
    let mut my = y - GAP_SMALL;
    for r in m.menu.iter().rev() {
        my -= bar;
        ui.showing(&r.label, |ui| {
            let rw = ui.button_icon_width(r.label.as_str(), faraday_atoms::Look::from(r.style));
            button::draw(r, ui, ((w - rw - PAD).max(PAD), my, None, bar));
        });
        my -= GAP_SMALL;
    }
}
