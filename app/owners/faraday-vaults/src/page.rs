use faraday_organisms::Ui;

use crate::{Model, Press, Vaults};

impl faraday_present::Page for Vaults {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        ui.within(Press::List, |ui| {
            faraday_vault_list::VaultList::draw(&model.0, ui);
        });
    }
}
