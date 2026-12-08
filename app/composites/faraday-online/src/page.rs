use faraday_device::frame::FrameSheetModel;
use faraday_devices::Devices;
use faraday_guide_sheet::GuideSheet;
use faraday_organisms::Ui;
use faraday_power::Power;
use faraday_kernel::{Show, View};
use faraday_present::aids::{Aids, Hands};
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
            Over::Strip(model) => model.draw(ui),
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
        }
    }
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Device(body) => body.aids(view, show).lifted(device_press),
            Body::Transfer(_) | Body::SelfTestFailed(_) => Aids::none(),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::Device(sheet) => sheet.aids(view, show).lifted(device_press),
            // The strip hands nothing of its own; the frame's sheets (Power, Devices, Guide) none.
            Over::Strip(_) | Over::Frame(_) => Aids::none(),
        }
    }
}
