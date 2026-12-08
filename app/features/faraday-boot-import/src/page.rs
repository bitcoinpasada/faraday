use faraday_organisms::{Ui, sheet};
use faraday_templates::menu_page;

use crate::{ANCHORS, BootImport, Model, Press};

impl faraday_present::Page for BootImport {
    type Press = Press;

    /// The passphrase and picture steps are a dialog over the page; the list is its blocks.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        if let Some(dialog) = &model.sheet {
            let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
            sheet::dialog(dialog, ui, (0.0, w, h));
            return;
        }
        menu_page::draw_content(&model.content, ui, ANCHORS[0]);
    }
}
