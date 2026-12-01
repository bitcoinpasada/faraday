use faraday_organisms::Ui;
use faraday_templates::menu_page;

use crate::{AddKey, Model, Press, SCROLL};

impl faraday_present::Page for AddKey {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        menu_page::draw_content(&model.0, ui, SCROLL);
    }
}
