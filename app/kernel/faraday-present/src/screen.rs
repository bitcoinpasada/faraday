//! The root's model for one frame (04 §4).

use faraday_kernel::{Line, Show};
use faraday_organisms::nav::BackLink;
use faraday_organisms::snackbar::{OnShow, SnackbarModel};
use faraday_organisms::{Pressed, Shown, Ui};
use faraday_port::values::Anchor;
use faraday_templates::screen::{FrameModel, GuideKind, Refusal};
use faraday_text::Text;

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
    pub note: Option<NoteOn<'s>>,
    /// The last refused press's reason, the layer pressed and what it showed (04 §12.6.2, V26),
    /// worded by [`refused_line`]: the template of that layer draws it at its foot.
    pub refused: Option<Refusal>,
    /// Guide beside the page while it stands as the pane or the strip, with the model that draws
    /// it: the screen template places it (`faraday_templates::panes::guide_place`) and the page
    /// gives nothing.
    pub guide: Option<(GuideKind, Box<dyn GuideDrawn<R> + 's>)>,
}

/// The note on show as a frame draws it: its bar, the number its rise is keyed by and its time
/// left (04 §10).
pub struct NoteOn<'s> {
    /// The words of the note.
    pub bar: SnackbarModel<'s>,
    /// The note's number, from the runtime.
    pub id: u32,
    /// Milliseconds of its time left.
    pub left_ms: u64,
}

/// The note the runtime has up, worded for the frame: every product's frame fills
/// `ScreenModel::note` with this, so none words a note itself.
pub fn note_on(show: &Show<'_>) -> Option<NoteOn<'static>> {
    show.note().map(|up| {
        let text = match up.note.words(show) {
            Line::Fixed(text) => Shown::plain(text),
            Line::Filled(text) => Shown::made(text),
        };
        NoteOn {
            bar: SnackbarModel { text },
            id: up.id,
            left_ms: up.left_ms,
        }
    })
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

/// A page's way back as the top app bar draws it (DESIGN §4.1): where it lands by name, "Back to"
/// the name, the same phrase as the chevron's tooltip, and its press. Every page and product
/// words it here, so none writes the phrase itself.
pub fn way_back<'s, A>(name: Shown<'s>, press: A, show: &Show<'_>) -> BackLink<'s, A> {
    let phrase = Shown::made(Text::of(&faraday_strings::fill(
        show.strings().bar_back_to,
        &[name.as_str()],
    )));
    BackLink {
        name,
        tip: phrase.clone(),
        phrase,
        press,
    }
}

/// A body or sheet enum draws the variant it holds, each page's presses lifted into the root's
/// `R` (`Ui::within`).
pub trait Drawn<R: Pressed> {
    /// Draws the screen onto a surface.
    fn draw(&self, ui: &mut Ui<'_, R>);
}

/// Guide's model as the root draws it where the screen template places it, its presses lifted
/// into the root's `R` (`Ui::within`).
pub trait GuideDrawn<R: Pressed> {
    /// Draws Guide as `kind` in the box `(x, y, w, h)`.
    fn draw(&self, ui: &mut Ui<'_, R>, kind: GuideKind, at: (f32, f32, f32, f32));
}

/// What a root's `frame` calls once it has the model.
pub fn draw<B: Drawn<R>, O: Drawn<R>, R: Pressed>(
    m: &ScreenModel<'_, B, O, R>,
    ui: &mut Ui<'_, R>,
) {
    let guide = |ui: &mut Ui<'_, R>, kind, at| {
        if let Some((_, g)) = &m.guide {
            g.draw(ui, kind, at);
        }
    };
    faraday_templates::screen::draw(
        m.page,
        &m.frame,
        ui,
        |ui| m.body.draw(ui),
        &m.over,
        |sheet, ui| sheet.draw(ui),
        m.note.as_ref().map(|n| {
            (
                &n.bar,
                OnShow {
                    id: Anchor {
                        scope: "note",
                        n: n.id,
                    },
                    left_ms: n.left_ms,
                    close: None,
                },
            )
        }),
        m.refused.clone(),
        m.guide
            .as_ref()
            .map(|(kind, _)| (*kind, &guide as faraday_templates::screen::GuideDraw<'_, R>)),
    );
}
