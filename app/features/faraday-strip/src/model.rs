use faraday_organisms::sheet::SheetModel;
use faraday_organisms::{ButtonModel, Pressed, Style};
use faraday_organisms_online::strip::{AidButton, DieModel, StripModel};
use faraday_present::aids::Aids;

use crate::Press;

/// What `present` works out for the screen (04 §2): the strip along the window's foot, and the
/// Samples sheet over the page while it is open.
pub struct Model<'s> {
    pub(crate) bar: StripModel<'s, Press>,
    pub(crate) sheet: Option<SheetModel<'s, Press>>,
}

impl Model<'_> {
    /// The Samples sheet is open.
    #[must_use]
    pub fn sheet_open(&self) -> bool {
        self.sheet.is_some()
    }
}

impl<'s> Model<'s> {
    /// The strip with the aids of the page or sheet on show stood in its bar, after Size
    /// (DESKTOP-HOST §3), the strip's own presses lifted into the frame's by `lift`. The aids
    /// come through `faraday_present::aids` each frame from what is on show, so another page's
    /// aids are gone with it. The main press is filled, the others tonal.
    #[must_use]
    pub fn host<R: Pressed>(self, aids: Aids<'s, R>, lift: fn(Press) -> R) -> Hosted<'s, R> {
        let mut bar = self.bar.lifted(lift);
        let handed = aids.into_parts();
        // The button that opens the choices is the strip's own, worded by the page's die.
        let rolls = bar.aids.rolls.take();
        bar.aids.rolls = handed.die.as_ref().and(rolls);
        if let Some(die) = handed.die {
            if let Some(rolls) = &mut bar.aids.rolls {
                rolls.label = die.per;
            }
            bar.aids.die = Some(DieModel {
                face: die.face,
                tumble: die.tumble,
            });
            bar.aids.choices = die
                .choices
                .into_iter()
                .map(|(label, offered, chosen)| {
                    ButtonModel::new(label, Style::Text, offered).chosen(chosen)
                })
                .collect();
        }
        bar.aids.buttons = handed
            .buttons
            .into_iter()
            .map(|a| AidButton {
                button: ButtonModel {
                    label: a.label,
                    style: if a.main { Style::Filled } else { Style::Tonal },
                    offered: a.offered,
                    chosen: false,
                    icon: None,
                },
                short: a.short,
                main: a.main,
            })
            .collect();
        bar.aids.lines = handed.lines;
        Hosted {
            bar,
            sheet: self.sheet,
            lift,
            apart: false,
        }
    }
}

/// The strip as the frame draws it: its bar holding the aids of what is on show, its presses the
/// frame's, and the Samples sheet over the page while it is open.
pub struct Hosted<'s, R> {
    pub(crate) bar: StripModel<'s, R>,
    pub(crate) sheet: Option<SheetModel<'s, Press>>,
    pub(crate) lift: fn(Press) -> R,
    /// The bar is the host's and is drawn apart, in the window round a preview's frame; the
    /// sheet is the app's.
    pub(crate) apart: bool,
}

/// The strip holds the aids of what is on show and hands none of its own.
impl<R> faraday_present::aids::NoPage for Hosted<'_, R> {}

impl<R> Hosted<'_, R> {
    /// The Samples sheet is open.
    #[must_use]
    pub fn sheet_open(&self) -> bool {
        self.sheet.is_some()
    }

    /// The bar left to the host, which draws it beside the app's frame; the Samples sheet stays
    /// the app's.
    #[must_use]
    pub fn apart(mut self) -> Self {
        self.apart = true;
        self
    }

    /// The bar's height, dp: taller while the computer's die stands in it.
    #[must_use]
    pub fn foot(&self) -> f32 {
        self.bar.height()
    }

    /// How many aids stand in the bar.
    #[must_use]
    pub fn aids(&self) -> usize {
        self.bar.aids.buttons.len()
    }
}
