use faraday_organisms::Ui;
use faraday_organisms::session_pane;
use faraday_templates::screen::page_room;

use crate::{Model, Press, Session};

impl faraday_present::Page for Session {
    type Press = Press;

    /// The pane's card, from the top of the room the frame gives it.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        let (w, _) = page_room(ui);
        session_pane::draw(&model.pane, ui, (0.0, 0.0, w));
    }
}
