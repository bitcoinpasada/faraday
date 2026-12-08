//! The Decode page: the step-flow template over Decode's flow (`docs/FLOW-CONTAINER.md`).

use faraday_organisms::Ui;
use faraday_templates::flow;

use crate::{Decode, Model, Press};

impl faraday_present::Page for Decode {
    type Press = Press;

    /// The flow's template.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        flow::draw(model, ui);
    }
}
