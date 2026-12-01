use faraday_organisms::Ui;
use faraday_present::{Drawn, Page};

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Online(body) => ui.within(Press::App, |ui| body.draw(ui)),
            Body::Settings(model) => ui.within(Press::Settings, |ui| {
                <faraday_settings::Settings as Page>::draw(model, ui);
            }),
            Body::Vaults(model) => ui.within(Press::Vaults, |ui| {
                <faraday_vaults::Vaults as Page>::draw(model, ui);
            }),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::Online(sheet) => ui.within(Press::App, |ui| sheet.draw(ui)),
            // A vault page's sheet: a dialog on a wide panel, the small panel's sheet on a small
            // one, as the frame's own sheets are drawn.
            Over::Vaults(sheet) => ui.within(
                |p| Press::Vaults(faraday_vaults::Press::Contents(p)),
                |ui| {
                    let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                    faraday_organisms::sheet::dialog(&sheet.0, ui, (0.0, w, h));
                },
            ),
        }
    }
}
