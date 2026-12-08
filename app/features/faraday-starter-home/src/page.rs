use faraday_organisms::Ui;
use faraday_templates::menu_page;

use crate::{Model, Press, StarterHome};

impl faraday_present::Page for StarterHome {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        menu_page::draw(&model.page, ui);
    }
}
