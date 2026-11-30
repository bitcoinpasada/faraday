use faraday_organisms::Ui;

use crate::{Model, Press, Vaults};

impl faraday_present::Page for Vaults {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        match model {
            Model::List(list) => ui.within(Press::List, |ui| {
                faraday_vault_list::VaultList::draw(list, ui);
            }),
            Model::Unlock(unlock) => ui.within(Press::Unlock, |ui| {
                faraday_vault_unlock::VaultUnlock::draw(unlock, ui);
            }),
        }
    }
}
