//! The stepper (09 §3.2).

use faraday_tokens::palette::Role;

use crate::Pressed;
use crate::offered::Offered;
use crate::shown::Shown;
use crate::ui::Ui;
use faraday_draw::icons::Icon;
use faraday_tokens::dims::{
    GAP, ICON_BUTTON, STEPPER_COUNT_W, STEPPER_LABEL_COL, STEPPER_LABEL_TEXT, STEPPER_VALUE_TEXT,
};

/// A stepper: a label, a count between two icon buttons, and what each of them offers.
pub struct StepperModel<'s, A> {
    /// The text shown.
    pub label: Shown<'s>,
    /// The count shown between the buttons.
    pub value: usize,
    /// What the minus button offers: its press, its refusal, or none at the count's bound.
    pub minus: Offered<A>,
    /// What the plus button offers.
    pub plus: Offered<A>,
    /// The tips of the minus and the plus button.
    pub tips: (&'s str, &'s str),
}

/// Draws the stepper's row at (x, y) in a width `w`, design units. Returns the height it took.
pub fn draw<A: Pressed>(m: &StepperModel<'_, A>, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32 {
    ui.showing(&m.label, |ui| {
        ui.stepper(at, m.label.as_str(), m.value, (&m.minus, &m.plus), m.tips);
    });
    ICON_BUTTON
}

impl<A: Pressed> Ui<'_, A> {
    /// A stepper (`docs/DESIGN.md` §4.2): `label`, then its count between
    /// two outlined icon buttons, − pressing `minus` and + pressing
    /// `plus`, in a row [`ICON_BUTTON`] tall at (x, y) in a width `w`. On
    /// a small panel the buttons stand at the row's right end; on the
    /// wide layout [`STEPPER_LABEL_COL`] in from the label's start, or
    /// past a longer label, so they never cover it. Each button is drawn
    /// as it is offered: one offered nothing is faint and takes no press,
    /// one refused and drawn dimmed is faint and still takes its press.
    /// The bounds are the presses' own.
    pub fn stepper(
        &mut self,
        (x, y, w): (f32, f32, f32),
        label: &str,
        value: usize,
        (minus, plus): (&Offered<A>, &Offered<A>),
        tips: (&str, &str),
    ) {
        let role = STEPPER_LABEL_TEXT;
        let span = 2.0 * ICON_BUTTON + STEPPER_COUNT_W;
        let bx = if self.compact {
            x + w - span
        } else {
            x + (self.measure_as(role, label) + GAP).max(STEPPER_LABEL_COL)
        };
        let h = ICON_BUTTON;
        // A one-line slot up to the buttons: larger text fits down to
        // Standard there (`docs/TEXT-SIZE.md` §3).
        let room = (bx - GAP - x).max(0.0);
        self.text_fit_as((x, y, h, room), role, Role::OnSurfaceVariant, label);
        let less = (bx, y);
        self.offered_icon_button(less, Icon::Remove, tips.0, minus);
        let v = value.to_string();
        let vw = self.measure_as(STEPPER_VALUE_TEXT, &v);
        let vx = bx + h + (STEPPER_COUNT_W - vw) / 2.0;
        self.text_mid_as((vx, y, h), STEPPER_VALUE_TEXT, Role::OnSurface, &v);
        let more = (bx + h + STEPPER_COUNT_W, y);
        self.offered_icon_button(more, Icon::Add, tips.1, plus);
    }

    /// An outlined icon button drawn as `offered` says.
    fn offered_icon_button(&mut self, at: (f32, f32), icon: Icon, tip: &str, offered: &Offered<A>) {
        self.offered(offered, |ui, press, _| match press {
            Some(press) => ui.outlined_icon_button(at, icon, tip, true, press),
            None => ui.outlined_icon_button_off(at, icon),
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::offered::{Drawn, Offered};
    use crate::ui::testing::*;

    /// Invariant: Each stepper button takes a press as it is offered: none offered nothing, its press when offered, and its press when refused and drawn dimmed, so the app can say why.
    /// Regression: A refused button is drawn faint and takes no press, so the reason never shows; or a button at its bound still takes one.
    /// Owner: kit
    #[test]
    fn each_stepper_button_takes_a_press_as_it_is_offered() {
        let presses = |minus: Offered<P>, plus: Offered<P>| {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                ui.stepper(
                    (20.0, 20.0, 400.0),
                    "Keys",
                    3,
                    (&minus, &plus),
                    ("Less", "More"),
                );
            });
            out.hits.iter().map(|h| h.press).collect::<Vec<_>>()
        };
        assert_eq!(
            presses(Offered::No, Offered::Refused(P(2), Drawn::Dimmed)),
            vec![P(2)]
        );
        assert_eq!(presses(Offered::Yes(P(1)), Offered::No), vec![P(1)]);
    }
}
