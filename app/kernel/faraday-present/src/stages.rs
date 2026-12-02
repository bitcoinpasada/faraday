//! The two stages of a screen (04 §2).

use faraday_kernel::{Feature, Show, View};
use faraday_organisms::{Pressed, Ui};

/// The first stage. The model may name the kit's model types (`Offered`, `Content`, a template's
/// model), never a drawing function.
/// A feature that is shown.
pub trait Present: Feature {
    /// The model the page is drawn from.
    type Model<'s>
    where
        Self: 's;

    /// Works out the model from the state, the view and what to show.
    fn present<'s>(state: &'s Self::State, view: &View<'s>, show: &Show<'s>) -> Self::Model<'s>;
}

/// The second stage. `Press` is what a press on this page sends (04 §2.1); `Msg` is `From<Press>`,
/// checked where `Page` is implemented.
/// A feature whose page is drawn.
pub trait Page: Present {
    /// The press the page gives.
    type Press: Pressed;

    /// Draws the page from the model.
    fn draw(model: &Self::Model<'_>, ui: &mut Ui<'_, Self::Press>);
}
