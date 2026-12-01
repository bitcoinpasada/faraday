use faraday_organisms::Ui;

use crate::{Model, Press, Vaults};

impl faraday_present::Page for Vaults {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        match model {
            Model::List(list) => ui.within(Press::List, |ui| {
                faraday_vault_list::VaultList::draw(list, ui);
            }),
            Model::Contents(contents) => ui.within(Press::Contents, |ui| {
                faraday_vault_contents::VaultContents::draw(contents, ui);
            }),
            Model::Codes(codes) => ui.within(Press::Totp, |ui| {
                faraday_totp::Totp::draw(codes, ui);
            }),
            Model::Gpg(gpg) => ui.within(Press::Gpg, |ui| {
                <faraday_gpg::Gpg as faraday_present::Page>::draw(gpg, ui);
            }),
            Model::Unlock(unlock) => ui.within(Press::Unlock, |ui| {
                faraday_vault_unlock::VaultUnlock::draw(unlock, ui);
            }),
        }
    }
}
