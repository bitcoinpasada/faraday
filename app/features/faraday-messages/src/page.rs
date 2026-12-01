use faraday_organisms::Ui;
use faraday_templates::flow;

use crate::{Messages, Model, Press};

impl faraday_present::Page for Messages {
    type Press = Press;

    /// The flow's template, its presses lifted into the feature's.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        match model {
            Model::Sign(m) => ui.within(Press::Sign, |ui| flow::draw(m, ui)),
            Model::Check(m) => ui.within(Press::Check, |ui| flow::draw(m, ui)),
        }
    }
}
