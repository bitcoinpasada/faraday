use faraday_kernel::{Show, View};
use faraday_present::aids::{Aids, Hands};
use faraday_organisms::Ui;
use faraday_organisms::sheet;
use faraday_present::{Drawn, Page};
use faraday_templates::menu_page;

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Check(m) => menu_page::draw(&m.page, ui),
            Body::SeedCheck(m) | Body::MultisigCheck(m) => ui.within(Press::SeedChecks, |ui| {
                faraday_seed_checks::SeedChecks::draw(m, ui)
            }),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::Backups(dialog) => {
                let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                sheet::dialog(dialog, ui, (0.0, w, h));
            }
        }
    }
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Check(_) | Body::SeedCheck(_) | Body::MultisigCheck(_) => Aids::none(),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::Backups(_) => Aids::none(),
        }
    }
}
