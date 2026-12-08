use faraday_kernel::{Show, View};
use faraday_present::aids::{Aids, Hands};
use faraday_organisms::Ui;
use faraday_organisms::sheet;
use faraday_present::Drawn;
use faraday_templates::menu_page;

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Files(m) => menu_page::draw(&m.page, ui),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::File(dialog) => {
                let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                sheet::dialog(dialog, ui, (0.0, w, h));
            }
            Over::Visit(dialog) => ui.within(Press::StickVisit, |ui| {
                let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                sheet::dialog(dialog, ui, (0.0, w, h));
            }),
            Over::Import(model) => ui.within(Press::BootImport, |ui| {
                <faraday_boot_import::BootImport as faraday_present::Page>::draw(model, ui)
            }),
            Over::Zeroing(model) => ui.within(Press::Zeroing, |ui| {
                <faraday_zeroing::Zeroing as faraday_present::Page>::draw(model, ui)
            }),
        }
    }
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Files(_) => Aids::none(),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::File(_) | Over::Visit(_) | Over::Zeroing(_) | Over::Import(_) => Aids::none(),
        }
    }
}
