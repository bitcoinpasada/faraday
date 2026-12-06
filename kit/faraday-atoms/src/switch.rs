//! The switch control (09 §3.2).

use faraday_tokens::dims::{
    GAP, STATE_FOCUS, STATE_HOVER, STATE_PRESS, SWITCH_EDGE, SWITCH_H, SWITCH_HANDLE_OFF,
    SWITCH_HANDLE_ON, SWITCH_HANDLE_PRESSED, SWITCH_STATE, SWITCH_W, TOUCH, alpha_of, shape_full,
};
use faraday_tokens::palette::Role;
use faraday_tokens::type_roles::BODY_L;

use crate::Pressed;
use crate::offered::Offered;
use crate::shown::Shown;
use crate::ui::Ui;

/// A switch row: its label, whether it is on, and what the switch offers. Not offered, the
/// switch is drawn and takes no press.
pub struct SwitchModel<'s, A> {
    /// Whether it is on.
    pub on: bool,
    /// Whether the press is offered, and how it shows.
    pub offered: Offered<A>,
    /// The row's label, at its start.
    pub label: Shown<'s>,
}

/// Draws the switch's row at (x, y) in a width `w`, design units. Returns the height it took.
pub fn draw<A: Pressed>(m: &SwitchModel<'_, A>, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32 {
    ui.showing(&m.label, |ui| {
        ui.switch_row(at, m.label.as_str(), m.on, &m.offered)
    })
}

impl<A: Pressed> Ui<'_, A> {
    /// A switch in a list row (`docs/DESIGN.md` §4.2): `label` in body large at the row's start,
    /// cut to fit before the switch, and the switch at its end, in a row [`TOUCH`] tall at (x, y)
    /// in a width `w`. The switch is drawn as `offered` says. Returns the row's height.
    pub fn switch_row(
        &mut self,
        (x, y, w): (f32, f32, f32),
        label: &str,
        on: bool,
        offered: &Offered<A>,
    ) -> f32 {
        let h = TOUCH;
        let sx = x + w - SWITCH_W;
        let room = (sx - GAP - x).max(0.0);
        self.text_fit_as((x, y, h, room), BODY_L, Role::OnSurface, label);
        let sy = y + (h - SWITCH_H) / 2.0;
        self.offered(offered, |ui, press, _| ui.switch_with(sx, sy, on, press));
        h
    }

    /// A switch (Material's) at (x, y), [`SWITCH_W`] by [`SWITCH_H`]: on,
    /// its track in primary and its handle in on-primary at the right;
    /// off, its track in surface-container-highest edged in outline and a
    /// smaller handle in outline at the left; pressed, the handle larger.
    /// A press takes `action`, in a target at least a touch target tall.
    pub fn switch(&mut self, x: f32, y: f32, on: bool, action: A) {
        self.switch_with(x, y, on, Some(action));
    }

    /// [`Ui::switch`] that takes a press only when `action` is given.
    pub fn switch_with(&mut self, x: f32, y: f32, on: bool, action: Option<A>) {
        let (w, h) = (SWITCH_W, SWITCH_H);
        let r = shape_full(h);
        let pressed = action.is_some() && self.pointer_down_on(x, y, w, h);
        let over = action.is_some() && self.pointer_over(x, y, w, h);
        let lit = over || action.as_ref().is_some_and(|a| self.is_focused(a));
        let (handle, layer) = if on {
            self.fill(x, y, w, h, r, Role::Primary);
            let handle = if pressed {
                Role::PrimaryContainer
            } else {
                Role::OnPrimary
            };
            (handle, Role::Primary)
        } else {
            self.fill(x, y, w, h, r, Role::SurfaceContainerHighest);
            let edge = self.rect(x, y, w, h);
            let color = self.col(Role::Outline);
            self.c
                .stroke_rounded_rect(edge, r * self.f, SWITCH_EDGE * self.f, color);
            // Material's switch: the off handle in outline, and in
            // on-surface-variant while hovered, focused or pressed.
            let handle = if pressed || lit {
                Role::OnSurfaceVariant
            } else {
                Role::Outline
            };
            (handle, Role::OnSurface)
        };
        let d = if pressed {
            SWITCH_HANDLE_PRESSED
        } else if on {
            SWITCH_HANDLE_ON
        } else {
            SWITCH_HANDLE_OFF
        };
        // The handle's centre: a track's height from the end it rests at.
        let cx = if on { x + w - h / 2.0 } else { x + h / 2.0 };
        let cy = y + h / 2.0;
        if let Some(action) = action {
            // Material's switch lays its state layer on the handle; the
            // ring is round the track.
            self.press_custom((x, y, w, h), action, |ui, a| {
                let focused = ui.is_focused(a);
                let over = ui.over.unwrap_or(false);
                let opacity = if over && ui.down {
                    Some(STATE_PRESS)
                } else if focused {
                    Some(STATE_FOCUS)
                } else if over {
                    Some(STATE_HOVER)
                } else {
                    None
                };
                if let Some(o) = opacity {
                    let s = SWITCH_STATE / 2.0;
                    let wash = layer.with_alpha(alpha_of(o));
                    ui.wash(cx - s, cy - s, 2.0 * s, 2.0 * s, s, wash);
                }
                ui.focus_ring((x, y, w, h, r), a);
            });
        }
        self.dot(cx, cy, d / 2.0, handle);
    }
}

#[cfg(test)]
mod tests {
    use crate::offered::{Drawn, Offered};
    use crate::ui::testing::*;

    /// Invariant: A switch row's switch takes a press as it is offered (none offered nothing, its press when offered or refused and dimmed), and its press is at the row's end, past its label.
    /// Regression: The row's switch is drawn over its label at the start, or a switch offered nothing still takes a press.
    /// Owner: kit
    #[test]
    fn a_switch_rows_switch_is_at_its_end_and_takes_a_press_as_offered() {
        let hits = |offered: Offered<P>| {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                ui.switch_row((20.0, 20.0, 400.0), "Low error correction", true, &offered);
            });
            out.hits
                .iter()
                .map(|h| (h.press, h.rect))
                .collect::<Vec<_>>()
        };
        assert!(hits(Offered::No).is_empty());
        assert_eq!(
            hits(Offered::Refused(P(2), Drawn::Dimmed))
                .iter()
                .map(|h| h.0)
                .collect::<Vec<_>>(),
            vec![P(2)]
        );
        let on = hits(Offered::Yes(P(1)));
        assert_eq!(on.len(), 1);
        // At 160 dpi a design unit is a pixel.
        assert!(
            on[0].1.x as f32 > 20.0 + 400.0 / 2.0,
            "the switch at the row's end"
        );
    }
}
