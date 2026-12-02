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

/// The vault area's sheets over a page, as 06 §4.2's `Over::Vaults` holds them: the contents'
/// Load sheet and the sheet of seeds kept with no passphrase. Its presses are the contents'.
pub struct SheetModel<'s>(pub DialogModel<'s, faraday_vault_contents::Press>);
