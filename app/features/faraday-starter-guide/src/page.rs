use faraday_organisms::{Ui, guide};
use faraday_templates::menu_page;

use crate::{Model, Press, SheetModel, StarterGuide};

impl faraday_present::Page for StarterGuide {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        menu_page::draw(&model.page, ui);
    }
}

impl StarterGuide {
    /// The reading sheet over the page, drawn by the guide's sheet component.
    pub fn draw_sheet(model: &SheetModel<'_>, ui: &mut Ui<'_, Press>) {
        let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
        guide::draw_sheet(&model.guide, ui, (w, h));
    }
}
