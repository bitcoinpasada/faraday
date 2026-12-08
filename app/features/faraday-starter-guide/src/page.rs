use faraday_organisms::Ui;
use faraday_templates::menu_page;

use crate::{Model, Press, StarterGuide};

impl faraday_present::Page for StarterGuide {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        menu_page::draw(&model.page, ui);
    }
}
