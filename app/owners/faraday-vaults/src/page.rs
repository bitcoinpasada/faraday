use faraday_organisms::Ui;

use crate::{Model, Press, SheetModel, Vaults};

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

impl SheetModel<'_> {
    /// Draws the sheet on a panel `w` by `h` through the sheet organism (a dialog on a wide panel,
    /// the small panel's sheet on a small one), its presses lifted to the area's.
    pub fn draw(&self, ui: &mut Ui<'_, Press>, (w, h): (f32, f32)) {
        match self {
            SheetModel::Contents(dialog) => ui.within(Press::Contents, |ui| {
                faraday_organisms::sheet::dialog(dialog, ui, (0.0, w, h));
            }),
            SheetModel::Gpg(dialog) => ui.within(Press::Gpg, |ui| {
                faraday_organisms::sheet::dialog(dialog, ui, (0.0, w, h));
            }),
            SheetModel::Unlock(dialog) => ui.within(Press::Unlock, |ui| {
                faraday_organisms::sheet::dialog(dialog, ui, (0.0, w, h));
            }),
            SheetModel::List(dialog) => ui.within(Press::List, |ui| {
                faraday_organisms::sheet::dialog(dialog, ui, (0.0, w, h));
            }),
        }
    }
}
