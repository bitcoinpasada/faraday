use faraday_organisms::Ui;
use faraday_present::{Drawn, Page};
use faraday_templates::menu_page;

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Home(m) => ui.within(Press::Home, |ui| {
                faraday_starter_home::StarterHome::draw(m, ui);
            }),
            Body::Install(m) => ui.within(Press::Install, |ui| {
                faraday_install::Install::draw(m, ui);
            }),
            Body::Appearance(m) | Body::About(m) => ui.within(Press::Appearance, |ui| {
                faraday_starter_appearance::StarterAppearance::draw(m, ui);
            }),
            Body::Templates(m) => ui.within(Press::Templates, |ui| {
                faraday_print_templates::PrintTemplates::draw(m, ui);
            }),
            Body::Guide(m) => ui.within(Press::Guide, |ui| {
                faraday_starter_guide::StarterGuide::draw(m, ui);
            }),
            Body::Tools(m) | Body::Cards(m) => menu_page::draw(&m.page, ui),
            Body::Make(m) => ui.within(Press::Make, |ui| faraday_templates::flow::draw(&**m, ui)),
            Body::Start(m) => ui.within(Press::Start, |ui| {
                faraday_starter_start::StarterStart::draw(m, ui);
            }),
            Body::Transfer(m) => ui.within(Press::Transfer, |ui| {
                faraday_transfer::Transfer::draw(m, ui);
            }),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::Scan(m) => ui.within(Press::Scan, |ui| faraday_scan::Scan::draw(m, ui)),
            Over::Secrets(dialog) => {
                let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                faraday_organisms::sheet::dialog(dialog, ui, (0.0, w, h));
            }
            Over::Install(m) => ui.within(Press::Install, |ui| {
                faraday_install::Install::draw(m, ui);
            }),
            Over::Start(m) => ui.within(Press::Start, |ui| {
                faraday_starter_start::StarterStart::draw_sheet(m, ui);
            }),
            Over::Guide(m) => ui.within(Press::Guide, |ui| {
                faraday_starter_guide::StarterGuide::draw_sheet(m, ui);
            }),
        }
    }
}
