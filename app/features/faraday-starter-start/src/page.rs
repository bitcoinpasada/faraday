use faraday_organisms::{Ui, sheet};
use faraday_templates::menu_page;

use crate::{Model, Press, SheetModel, StarterStart};

impl faraday_present::Page for StarterStart {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        menu_page::draw(&model.page, ui);
    }
}

impl StarterStart {
    /// The Restart sheet over the page: a dialog on a wide window, the small window's sheet on a
    /// small one.
    pub fn draw_sheet(model: &SheetModel<'_>, ui: &mut Ui<'_, Press>) {
        let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
        sheet::dialog(&model.dialog, ui, (0.0, w, h));
    }
}
