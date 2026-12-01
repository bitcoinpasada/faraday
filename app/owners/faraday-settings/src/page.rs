use faraday_organisms::Ui;
use faraday_templates::menu_page;

use crate::{Model, Press, Settings};

impl faraday_present::Page for Settings {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        match model {
            Model::Settings(page) => menu_page::draw(page, ui),
            Model::SetTime(body) => menu_page::draw_content(body, ui, crate::SCROLL_TIME),
        }
    }
}
