use faraday_device::frame::FrameSheetModel;
use faraday_devices::Devices;
use faraday_guide_sheet::GuideSheet;
use faraday_organisms::Ui;
use faraday_power::Power;
use faraday_present::{Drawn, Page as Drawable};
use faraday_transfer::Transfer;

use crate::{Body, Over, Press};

/// A page or sheet of the device composite draws with its presses lifted into the app's.
fn device_press(press: faraday_device::Press) -> Press {
    Press::Device(press)
}

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Device(body) => ui.within(device_press, |ui| body.draw(ui)),
            Body::Transfer(model) => ui.within(Press::Transfer, |ui| Transfer::draw(model, ui)),
            Body::SelfTestFailed(model) => ui.within(
                |p| device_press(faraday_device::Press::Power(p)),
                |ui| Power::draw_failed(model, ui),
            ),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::Device(sheet) => ui.within(device_press, |ui| sheet.draw(ui)),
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
                |ui| <faraday_word_list::WordList as Drawable>::draw(model, ui),
            ),
        }
    }
}
