use faraday_organisms::Ui;
use faraday_templates::menu_page;

use crate::{Model, Press, SeedChecks};

impl faraday_present::Page for SeedChecks {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        menu_page::draw_content(&model.content, ui, model.scroll);
    }
}
