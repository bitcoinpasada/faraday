use faraday_organisms::Ui;
use faraday_templates::flow;

use crate::{Lightning, Model, Press};

impl faraday_present::Page for Lightning {
    type Press = Press;

    /// The flow's template, its presses lifted into the feature's.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        match model {
            Model::Lightning(m) => ui.within(Press::Lightning, |ui| flow::draw(m, ui)),
            Model::Invoice(m) => ui.within(Press::Invoice, |ui| flow::draw(m, ui)),
        }
    }
}
