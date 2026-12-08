use faraday_kernel::{Show, View};
use faraday_present::aids::{Aids, Hands};
use faraday_calculators::Calculators;
use faraday_lightning::Lightning;
use faraday_organisms::Ui;
use faraday_ots_check::OtsCheck;
use faraday_present::Drawn;
use faraday_present::Page;
use faraday_templates::menu_page;

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Catalog(m) => menu_page::draw(&m.page, ui),
            Body::Tools(m) => ui.within(Press::Calculators, |ui| Calculators::draw(m, ui)),
            Body::Lightning(m) | Body::Invoice(m) => {
                ui.within(Press::Lightning, |ui| Lightning::draw(m, ui));
            }
            Body::OtsCheck(m) => ui.within(Press::OtsCheck, |ui| OtsCheck::draw(m, ui)),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, _ui: &mut Ui<'_, Press>) {
        match self {
            Over::None(never, _) => match *never {},
        }
    }
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Catalog(_)
            | Body::Tools(_)
            | Body::Lightning(_)
            | Body::Invoice(_)
            | Body::OtsCheck(_) => Aids::none(),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::None(never, _) => match *never {},
        }
    }
}
