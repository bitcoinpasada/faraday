use faraday_device::frame::FrameSheetModel;
use faraday_organisms::Ui;
use faraday_power::Power;
use faraday_present::{Drawn, Page};

use crate::{AppPress, Body, Over, Press};

/// A page or sheet of the device composite draws with its presses lifted into the app's.
fn device_press(press: faraday_device::Press) -> Press {
    Press::App(AppPress::Device(press))
}

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Device(body) => ui.within(device_press, |ui| body.draw(ui)),
            Body::Settings(model) => ui.within(Press::Settings, |ui| {
                <faraday_settings::Settings as Page>::draw(model, ui);
            }),
            Body::Vaults(model) => ui.within(Press::Vaults, |ui| {
                <faraday_vaults::Vaults as Page>::draw(model, ui);
            }),
            // The failed self-test page is not built yet.
            Body::SelfTestFailed(_) => todo!(),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::Device(sheet) => ui.within(device_press, |ui| sheet.draw(ui)),
            Over::Frame(FrameSheetModel::Power(model)) => {
                ui.within(
                    |p| device_press(faraday_device::Press::Power(p)),
                    |ui| {
                        Power::draw(model, ui);
                    },
                );
            }
            // A vault page's sheet: a dialog on a wide panel, the small panel's sheet on a small
            // one, as the frame's own sheets are drawn.
            Over::Vaults(sheet) => ui.within(
                |p| Press::Vaults(faraday_vaults::Press::Contents(p)),
                |ui| {
                    let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                    faraday_organisms::sheet::dialog(&sheet.0, ui, (0.0, w, h));
                },
            ),
            // The device check's sheet, which a vault page's eye waits behind where a keyboard or
            // screen that can capture is held (06 §7).
            Over::Frame(FrameSheetModel::Devices(model)) => {
                ui.within(
                    |p| device_press(faraday_device::Press::Devices(p)),
                    |ui| {
                        <faraday_devices::Devices as Page>::draw(model, ui);
                    },
                );
            }
            // The guide's sheet is not built yet.
            Over::Frame(FrameSheetModel::Guide(_)) => todo!(),
        }
    }
}
