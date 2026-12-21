use faraday_organisms::Ui;
use faraday_organisms::word_sheet;

use crate::{Model, Press, WordList};

impl faraday_present::Page for WordList {
    type Press = Press;

    /// The sheet over the page.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        let Some(sheet) = &model.sheet else { return };
        let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
        word_sheet::draw(sheet, ui, (w, h));
    }
}
