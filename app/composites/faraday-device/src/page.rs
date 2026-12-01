use faraday_home::Home;
use faraday_organisms::Ui;
use faraday_present::{Drawn, Page};

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Home(model) => ui.within(Press::Home, |ui| Home::draw(model, ui)),
            Body::Keys(body) => ui.within(Press::Keys, |ui| body.draw(ui)),
            Body::Wallets(body) => ui.within(Press::Wallets, |ui| body.draw(ui)),
            Body::Signing(body) => ui.within(Press::Signing, |ui| body.draw(ui)),
            Body::Checks(body) => ui.within(Press::Checks, |ui| body.draw(ui)),
            Body::Tools(body) => ui.within(Press::Tools, |ui| body.draw(ui)),
            Body::Files(body) => ui.within(Press::Files, |ui| body.draw(ui)),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::Keys(over) => ui.within(Press::Keys, |ui| over.draw(ui)),
            Over::Wallets(over) => ui.within(Press::Wallets, |ui| over.draw(ui)),
            Over::Signing(over) => ui.within(Press::Signing, |ui| over.draw(ui)),
            // No sheet of the scan feature or the other areas comes up yet.
            Over::Checks(over) => ui.within(Press::Checks, |ui| over.draw(ui)),
            Over::Tools(over) => ui.within(Press::Tools, |ui| over.draw(ui)),
            Over::Files(over) => ui.within(Press::Files, |ui| over.draw(ui)),
            Over::Published(dialog) => {
                let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                faraday_organisms::sheet::dialog(dialog, ui, (0.0, w, h));
            }
            // The sheet is a dialog on a wide panel and the small panel's sheet on a small one.
            Over::Secrets(dialog) => {
                let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                faraday_organisms::sheet::dialog(dialog, ui, (0.0, w, h));
            }
            // No sheet of the scan feature comes up yet.
            Over::Scan(_) => todo!(),
        }
    }
}
