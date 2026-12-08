use faraday_organisms::Ui;
use faraday_templates::menu_page::draw_content;

use crate::{Model, Press, SCROLL, Transfer};

impl faraday_present::Page for Transfer {
    type Press = Press;

    /// The menu-page template's one column of blocks.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        draw_content(model, ui, SCROLL);
    }
}
