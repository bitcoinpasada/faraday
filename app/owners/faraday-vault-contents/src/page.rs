use faraday_organisms::{Ui, content};
use faraday_templates::menu_page::page_span;
use faraday_templates::screen::page_room;

use crate::{Model, Press, VaultContents};

impl faraday_present::Page for VaultContents {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        let (cw, _) = page_room(ui);
        let (x, width) = page_span(ui.compact, 0.0, cw);
        content::draw(&model.0, ui, (x, 0.0, width));
    }
}
