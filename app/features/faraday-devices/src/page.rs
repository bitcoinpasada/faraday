use faraday_organisms::Ui;
use faraday_organisms::sheet;

use crate::{Devices, Model, Press};

impl faraday_present::Page for Devices {
    type Press = Press;

    /// The sheet on show: the whole window for a device let in by its targets, else a dialog on
    /// a wide panel and the small panel's sheet on a small one.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        let Some(dialog) = &model.sheet else { return };
        let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
        if model.full_screen {
            sheet::full_screen_dialog(dialog, ui, (0.0, w, h));
        } else {
            sheet::dialog(dialog, ui, (0.0, w, h));
        }
    }
}
