use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::SessionPress;

/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    /// The Wallets start page.
    WalletsStart(faraday_wallets::Model<'s>),
    /// The Wallets page.
    Wallets(faraday_wallets::Model<'s>),
    /// The Create a wallet page.
    Create(faraday_create::Model<'s>),
    /// The Restore a wallet page.
    Restore(faraday_restore::Model<'s>),
    /// The core wallet import page.
    CoreWallet(faraday_core_import::Model<'s>),
    /// The Explore page.
    Explore(faraday_addresses::ExploreModel<'s>),
    /// The Check an address page.
    CheckAddress(faraday_addresses::CheckModel<'s>),
    /// The silent payments page.
    Silent(faraday_silent::Model<'s>),
    /// The backup page.
    Backup(faraday_backup::Model<'s>),
    /// The backup flow page.
    BackupFlow(faraday_backup_flow::Model<'s>),
    /// The backups list page.
    Backups(faraday_backups_list::Model<'s>),
    /// The spend backup page.
    SpendBackup(faraday_spend_backup::Model<'s>),
}

/// The sheets over a page.
pub enum Over<'s> {
    /// The seeds feature's sheet.
    Seeds(faraday_seeds::Model<'s>),
    /// A wallet's Public files sheet.
    PublicFiles(faraday_public_files::Model<'s>),
    /// The chart's sheet: a holder's or a vault's name typed.
    Chart(faraday_wallets::Sheet<'s>),
}

impl<'s> Body<'s> {
    /// The frame fills the session pane into Wallets and its start page, Explore and Backups; a
    /// flow's page has its own panes.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        match self {
            Body::WalletsStart(m) | Body::Wallets(m) => m.fill_session(pane),
            Body::Explore(m) => m.fill_session(pane),
            Body::Backups(m) => m.fill_session(pane),
            _ => {}
        }
    }

    /// The frame fills the open row's details into the Wallets page.
    pub fn fill_details(
        &mut self,
        details: faraday_organisms::row_details::RowDetailsModel<'s, SessionPress>,
    ) {
        if let Body::WalletsStart(m) | Body::Wallets(m) = self {
            m.fill_details(details);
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
