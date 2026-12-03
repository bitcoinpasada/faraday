use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::SessionPress;

/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    WalletsStart(faraday_wallets::Model<'s>),
    Wallets(faraday_wallets::Model<'s>),
    Create(faraday_create::Model<'s>),
    Restore(faraday_restore::Model<'s>),
    CoreWallet(faraday_core_import::Model<'s>),
    Explore(faraday_addresses::ExploreModel<'s>),
    CheckAddress(faraday_addresses::Model<'s>),
    Silent(faraday_silent::Model<'s>),
    Backup(faraday_backup::Model<'s>),
    BackupFlow(faraday_backup_flow::Model<'s>),
    Backups(faraday_backups_list::Model<'s>),
    SpendBackup(faraday_spend_backup::Model<'s>),
}

/// The sheets over a page.
pub enum Over<'s> {
    Seeds(faraday_seeds::Model<'s>),
}

impl<'s> Body<'s> {
    /// The frame fills the session pane into Wallets and its start page; a flow's page has its
    /// own panes.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        if let Body::WalletsStart(m) | Body::Wallets(m) = self {
            m.fill_session(pane);
        }
    }

    /// The frame fills the one search into the page that declares it.
    pub fn fill_find(
        &mut self,
        find: &faraday_templates::menu_page::FindModel<'s, faraday_present::SearchPress>,
    ) {
        if let Body::WalletsStart(m) | Body::Wallets(m) = self {
            m.fill_find(find);
        }
    }
}
