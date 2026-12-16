//! The small panel's step flow (`docs/SMALL-PANEL.md` on `main`): one page for the open step,
//! scrolled in the room above the pin bar, and the pin bar: the flow's forward action stands at the panel's foot instead of at the card's end, so the forward
//! action never scrolls away. The bar's height is known from the model, so the page is laid out
//! for it in the same frame (04 §12.4).

use faraday_atoms::region::Region;
use faraday_atoms::{Pressed, Ui};
use faraday_tokens::dims::{
    COLUMN_MAX, FLOW_END_PAD, FLOW_PIN_H, FLOW_PIN_TOP, GAP, MARGIN_COMPACT,
};
use faraday_tokens::palette::Role;

use super::{FlowModel, Forward, card_scroll, column, foot};

/// The pin bar at the foot of a page `cw` by `h`: a hairline over a container, the refusal and
/// busy lines of the step (`notes` high, they stand where they are seen, not at the card's end
/// out of the scroll's view), then the buttons sharing the width.
fn pin_bar<A: Pressed>(
    (m, forward): (&FlowModel<'_, A>, &Forward<'_, A>),
    ui: &mut Ui<'_, A>,
    (cw, h): (f32, f32),
    notes: f32,
) {
    let y = h - FLOW_PIN_H - notes;
    ui.fill(
        0.0,
        y,
        cw,
        FLOW_PIN_H + notes,
        0.0,
        Role::SurfaceContainerLow,
    );
    ui.fill(0.0, y, cw, 1.0, 0.0, Role::OutlineVariant);
    let (x, w) = (MARGIN_COMPACT, cw - 2.0 * MARGIN_COMPACT);
    if notes > 0.0 {
        foot(m, ui, (x, y + FLOW_PIN_TOP, w));
    }
    forward.draw(false, ui, (x, y + FLOW_PIN_TOP + notes, w));
}

/// The page of the open step in the room `cw` by `h`.
pub(crate) fn page<A: Pressed>(m: &FlowModel<'_, A>, ui: &mut Ui<'_, A>, (cw, h): (f32, f32)) {
    let pin = m.forward.as_ref();
    let (x, w) = (MARGIN_COMPACT, (cw - 2.0 * MARGIN_COMPACT).min(COLUMN_MAX));
    // With the forward action pinned, the refusal and busy lines stand over it in the bar: a
    // reason at the card's end is out of the view of a page scrolled to the card's start, and a
    // press refused there would answer nothing a person can see.
    let notes = pin.map_or(0.0, |_| {
        ui.measured(|ui| foot(m, ui, (0.0, 0.0, cw - 2.0 * MARGIN_COMPACT)))
    });
    let view_h = h - pin.map_or(0.0, |_| FLOW_PIN_H + notes);
    let clip = ui.rect(0.0, 0.0, cw, view_h);
    ui.anchor(m.step);
    ui.set_step(m.step);
    let open = ui.region_open(Region::new(card_scroll(m.step, m.pane), clip));
    let used = column(m, ui, (x, GAP, w), (pin.is_some(), true, pin.is_none()));
    ui.region_close(open, GAP + used + FLOW_END_PAD - view_h);
    if let Some(forward) = pin {
        pin_bar((m, forward), ui, (cw, h), notes);
    }
}
