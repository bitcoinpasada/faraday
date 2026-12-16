use faraday_devices::Devices;
use faraday_guide_sheet::GuideSheet;
use faraday_online::FrameSheetModel;
use faraday_organisms::Ui;
use faraday_power::Power;
use faraday_present::{Drawn, Page};

use crate::{Body, DemoBody, DemoOver, Over, Press};

/// A press of the device composite's, lifted into the product's through the online app.
fn device_press(press: faraday_device::Press) -> Press {
    Press::App(faraday_online::Press::Device(press))
}

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Starter(body) => ui.within(Press::Outside, |ui| body.draw(ui)),
            // The Demo's whole screen: its own frame, page and sheets.
            Body::Demo(screen) => faraday_present::draw(&**screen, ui),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::Starter(sheet) => ui.within(Press::Outside, |ui| sheet.draw(ui)),
            Over::Frame(FrameSheetModel::Power(model)) => ui.within(
                |p| device_press(faraday_device::Press::Power(p)),
                |ui| Power::draw(model, ui),
            ),
            Over::Frame(FrameSheetModel::Devices(model)) => ui.within(
                |p| device_press(faraday_device::Press::Devices(p)),
                |ui| Devices::draw(model, ui),
            ),
            Over::Frame(FrameSheetModel::Guide(model)) => ui.within(
                |p| device_press(faraday_device::Press::Guide(p)),
                |ui| GuideSheet::draw(model, ui),
            ),
            Over::Frame(FrameSheetModel::WordList(model)) => ui.within(
                |p| device_press(faraday_device::Press::WordList(p)),
                |ui| <faraday_word_list::WordList as Page>::draw(model, ui),
            ),
        }
    }
}

impl Drawn<Press> for DemoBody<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            DemoBody::Online(body) => ui.within(Press::App, |ui| body.draw(ui)),
            DemoBody::Settings(model) => ui.within(Press::Settings, |ui| {
                <faraday_settings::Settings as Page>::draw(model, ui);
            }),
            DemoBody::Vaults(model) => ui.within(Press::Vaults, |ui| {
                <faraday_vaults::Vaults as Page>::draw(model, ui);
            }),
        }
    }
}

impl Drawn<Press> for DemoOver<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            DemoOver::Online(sheet) => ui.within(Press::App, |ui| sheet.draw(ui)),
            // A vault page's sheet: a dialog on a wide panel, the small panel's sheet on a small
            // one, as the frame's own sheets are drawn.
            DemoOver::Vaults(sheet) => ui.within(Press::Vaults, |ui| {
                let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                sheet.draw(ui, (w, h));
            }),
        }
    }
}
