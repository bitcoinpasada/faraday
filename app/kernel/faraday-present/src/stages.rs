//! The two stages of a screen (04 §2).

use faraday_kernel::{Feature, Show, View};
use faraday_organisms::{Pressed, Ui};

/// The first stage. The model may name the kit's model types (`Offered`, `Content`, a template's
/// model), never a drawing function.
pub trait Present: Feature {
    /// The model the page is drawn from.
    type Model<'s>
    where
        Self: 's;

    /// Works out the model from the state, the view and what to show.
    fn present<'s>(state: &'s Self::State, view: &View<'s>, show: &Show<'s>) -> Self::Model<'s>;

    /// Practice's aids of the page or sheet as `model` shows it (`docs/MODES.md` §6.3): worked
    /// out here from the model `present` made, read by the frame while it is on show and never
    /// drawn in it. A page that offers none keeps this default; a composite hands every page it
    /// holds through this ([`crate::aids::Hands`]).
    fn aids<'s>(
        _model: &Self::Model<'s>,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> crate::aids::Aids<'s, <Self as Page>::Press>
    where
        Self: Page,
    {
        crate::aids::Aids::none()
    }
}

/// The second stage. `Press` is what a press on this page sends (04 §2.1); `Msg` is `From<Press>`,
/// checked where `Page` is implemented.
pub trait Page: Present {
    /// The press the page gives.
    type Press: Pressed;

    /// Draws the page from the model.
    fn draw(model: &Self::Model<'_>, ui: &mut Ui<'_, Self::Press>);
}
