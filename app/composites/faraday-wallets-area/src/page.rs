use faraday_organisms::Ui;
use faraday_present::{Drawn, Page};

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::WalletsStart(m) | Body::Wallets(m) => {
                ui.within(Press::Wallets, |ui| faraday_wallets::Wallets::draw(m, ui))
            }
            Body::Create(m) => {
                ui.within(Press::Create, |ui| faraday_create::MakeWallet::draw(m, ui))
            }
            Body::Restore(m) => {
                ui.within(Press::Restore, |ui| faraday_restore::Restore::draw(m, ui))
            }
            Body::CoreWallet(m) => ui.within(Press::CoreImport, |ui| {
                faraday_core_import::CoreImport::draw(m, ui)
            }),
            Body::Explore(m) => ui.within(Press::Addresses, |ui| {
                faraday_addresses::Addresses::draw_explore(m, ui)
            }),
            Body::CheckAddress(m) => {
                ui.within(Press::Check, |ui| faraday_addresses::Check::draw(m, ui))
            }
            Body::Silent(m) => ui.within(Press::Silent, |ui| faraday_silent::Silent::draw(m, ui)),
            Body::Backup(m) => ui.within(Press::Backup, |ui| faraday_backup::BackUp::draw(m, ui)),
            Body::BackupFlow(m) => ui.within(Press::BackupFlow, |ui| {
                faraday_backup_flow::BackupFlow::draw(m, ui)
            }),
            Body::Backups(m) => ui.within(Press::BackupsList, |ui| {
                faraday_backups_list::BackupsList::draw(m, ui)
            }),
            Body::SpendBackup(m) => ui.within(Press::SpendBackup, |ui| {
                faraday_spend_backup::SpendBackup::draw(m, ui)
            }),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::Seeds(m) => ui.within(Press::Seeds, |ui| faraday_seeds::Seeds::draw(m, ui)),
            Over::PublicFiles(m) => ui.within(Press::PublicFiles, |ui| {
                faraday_public_files::PublicFiles::draw(m, ui)
            }),
            Over::Chart(m) => ui.within(Press::Wallets, |ui| m.draw(ui)),
        }
    }
}
