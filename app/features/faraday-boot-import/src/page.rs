use faraday_organisms::Ui;
use faraday_templates::menu_page;

use crate::{ANCHORS, BootImport, Model, Press, Step};

impl faraday_present::Page for BootImport {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        let scroll = match model.step {
            Step::List | Step::Vault => ANCHORS[0],
            Step::TextSeed => ANCHORS[1],
        };
        menu_page::draw_content(&model.content, ui, scroll);
    }
}
