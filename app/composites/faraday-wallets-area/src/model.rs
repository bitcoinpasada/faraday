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
    CheckAddress(faraday_addresses::Model<'s>),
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
}
