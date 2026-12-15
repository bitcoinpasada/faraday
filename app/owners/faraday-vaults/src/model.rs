use faraday_organisms::sheet::DialogModel;

/// What `present` works out for the screen (04 §2): Unlock's page while a vault is picked to
/// unlock (the list's Open, or a vault just made, F301), else the contents of the vault open, else the list's page, which Create is
/// part of; the other children's pages come with their tickets.
pub enum Model<'s> {
    /// The vault list.
    List(faraday_vault_list::Model<'s>),
    /// The unlock page.
    Unlock(faraday_vault_unlock::Model<'s>),
    /// The vault's contents.
    Contents(faraday_vault_contents::Model<'s>),
    /// One-time codes, over the vaults open.
    Codes(faraday_totp::Model<'s>),
    /// A GPG key's page, in place of the item's while a key of the open vaults is shown.
    Gpg(faraday_gpg::Model<'s>),
}

/// The vault area's sheets over a page, as 06 §4.2's `Over::Vaults` holds them, each declared by
/// the page it is over and drawn by the sheet organism with the area's presses (`SheetModel::draw`).
pub enum SheetModel<'s> {
    /// The contents' sheets: the Load sheet, the sheet of seeds kept with no passphrase and the
    /// item's dialogs.
    Contents(DialogModel<'s, faraday_vault_contents::Press>),
    /// **Restore a GPG key**: Files' public keys a restore begins from.
    Gpg(DialogModel<'s, faraday_gpg::Press>),
    /// **Open this copy?**, over Unlock: an older copy held unread.
    Unlock(DialogModel<'s, faraday_vault_unlock::Press>),
    /// **Add a key file**, over Make a new vault.
    List(DialogModel<'s, faraday_vault_list::Press>),
}

impl<'s> Model<'s> {
    /// The frame fills the session pane into the list's page, the one page of this owner that
    /// declares it.
    pub fn fill_session(
        &mut self,
        pane: faraday_organisms::session_pane::SessionPaneModel<'s, faraday_present::SessionPress>,
    ) {
        if let Model::List(list) = self {
            list.fill_session(pane);
        }
    }

    /// The frame fills the open row's details into the list's page.
    pub fn fill_details(
        &mut self,
        details: faraday_organisms::row_details::RowDetailsModel<'s, faraday_present::SessionPress>,
    ) {
        if let Model::List(list) = self {
            list.fill_details(details);
        }
    }

    /// The frame fills the one search into the list's page.
    pub fn fill_find(
        &mut self,
        find: &faraday_templates::menu_page::FindModel<'s, faraday_present::SearchPress>,
    ) {
        if let Model::List(list) = self {
            list.fill_find(find);
        }
    }

    /// Whether the list of vault files is the page shown: the one search has its place there.
    #[must_use]
    pub fn is_list(&self) -> bool {
        matches!(self, Model::List(list) if list.is_list())
    }
}
