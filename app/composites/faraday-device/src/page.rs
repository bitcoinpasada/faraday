use faraday_kernel::{Show, View};
use faraday_present::aids::{Aided, Aids, Hands};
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
            Over::Scan(model) => ui.within(Press::Scan, |ui| {
                <faraday_scan::Scan as Page>::draw(model, ui);
            }),
        }
    }
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Home(_) => Aids::none(),
            Body::Keys(body) => body.aids(view, show).lifted(Press::Keys),
            Body::Wallets(body) => body.aids(view, show).lifted(Press::Wallets),
            Body::Signing(body) => body.aids(view, show).lifted(Press::Signing),
            Body::Checks(body) => body.aids(view, show).lifted(Press::Checks),
            Body::Tools(body) => body.aids(view, show).lifted(Press::Tools),
            Body::Files(body) => body.aids(view, show).lifted(Press::Files),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::Keys(over) => over.aids(view, show).lifted(Press::Keys),
            Over::Wallets(over) => over.aids(view, show).lifted(Press::Wallets),
            Over::Signing(over) => over.aids(view, show).lifted(Press::Signing),
            Over::Checks(over) => over.aids(view, show).lifted(Press::Checks),
            Over::Tools(over) => over.aids(view, show).lifted(Press::Tools),
            Over::Files(over) => over.aids(view, show).lifted(Press::Files),
            Over::Published(_) | Over::Secrets(_) => Aids::none(),
            Over::Scan(model) => faraday_scan::Scan::aids(model, view, show).lifted(Press::Scan),
        }
    }
}
