//! The root's model for one frame (04 §4).

use faraday_kernel::{Line, Show};
use faraday_organisms::snackbar::SnackbarModel;
use faraday_organisms::{Pressed, Shown, Ui};
use faraday_port::values::Anchor;
use faraday_templates::screen::{FrameModel, Refusal};

/// The root's model for one frame.
pub struct ScreenModel<'s, B, O, R: Pressed> {
    /// Which page: the motion store's scope and the page turn's.
    pub page: Anchor,
    /// The screen template's model: navigation, top app bar, pills, busy line.
    pub frame: FrameModel<'s, R>,
    /// The page under the sheets: one variant per page the root holds.
    pub body: B,
    /// Sheets and dialogs over it, each with its anchor, the lowest first; only the top one takes
    /// presses.
    pub over: Vec<(Anchor, O)>,
    /// The note on show (04 §10).
    pub note: Option<SnackbarModel<'s>>,
    /// The last refused press's reason, the layer pressed and what it showed (04 §12.6.2, V26),
    /// worded by [`refused_line`]: the template of that layer draws it at its foot.
    pub refused: Option<Refusal>,
}

/// The refused press's reason the runtime keeps, worded for the frame with its layer: every
/// product's frame fills `ScreenModel::refused` with this, so none words it itself.
pub fn refused_line(show: &Show<'_>) -> Option<Refusal> {
    show.refused().map(|(note, layer, on)| {
        let words = match note.words(show) {
            Line::Fixed(text) => Shown::plain(text),
            Line::Filled(text) => Shown::made(text),
        };
        Refusal {
            layer,
            on,
            line: words,
        }
    })
}

/// A body or sheet enum draws the variant it holds, each page's presses lifted into the root's
/// `R` (`Ui::within`).
pub trait Drawn<R: Pressed> {
    /// Draws the screen onto a surface.
    fn draw(&self, ui: &mut Ui<'_, R>);
}

/// What a root's `frame` calls once it has the model.
pub fn draw<B: Drawn<R>, O: Drawn<R>, R: Pressed>(
    m: &ScreenModel<'_, B, O, R>,
    ui: &mut Ui<'_, R>,
) {
    faraday_templates::screen::draw(
        m.page,
        &m.frame,
        ui,
        |ui| m.body.draw(ui),
        &m.over,
        |sheet, ui| sheet.draw(ui),
        m.note.as_ref(),
        m.refused.clone(),
    );
}
