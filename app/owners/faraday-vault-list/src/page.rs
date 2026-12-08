use faraday_organisms::Ui;
use faraday_templates::{flow, menu_page};

use crate::{Model, Press, SCROLL, VaultList};

impl faraday_present::Page for VaultList {
    type Press = Press;

    /// The list on the menu page container; Make a new vault on the step-flow template, its
    /// presses lifted into the list's.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        match model {
            Model::List(content) => menu_page::draw_content(content, ui, SCROLL),
            Model::Create(m) => ui.within(Press::Flow, |ui| flow::draw(m, ui)),
        }
    }
}
