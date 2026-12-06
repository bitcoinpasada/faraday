//! The word pill (09 §3.2): a word that a press takes.

use faraday_tokens::palette::Role;

use crate::Pressed;
use crate::hits::Shape;
use crate::ui::Ui;

impl<A: Pressed> Ui<'_, A> {
    /// A word in a pill that a press opens in its list, where words are
    /// shown as they are made. Returns its width.
    pub fn word_pill(&mut self, x: f32, y: f32, word: &str, action: A) -> f32 {
        use faraday_tokens::dims::{BODY_M, SHAPE_S, TAG_H as h, TAG_PAD};
        let role = BODY_M.mono();
        let width = self.measure_as(role, word) + 2.0 * TAG_PAD;
        self.fill(x, y, width, h, SHAPE_S, Role::SurfaceContainerHighest);
        self.stroke(x, y, width, h, SHAPE_S, Role::Outline);
        self.text_mid_as((x + TAG_PAD, y, h), role, Role::OnSurface, word);
        self.press(
            Shape::new(x, y, width, h, SHAPE_S),
            Role::OnSurface.paint(),
            action,
        );
        width
    }
}
