/// The page under the sheets: the online app's, or an owner's, which the product presents from
/// `Tops` (06 §4.2).
pub enum Body<'s> {
    /// The online app's page.
    Online(faraday_online::Body<'s>),
    /// The vault area's page.
    Vaults(faraday_vaults::Model<'s>),
    /// The Settings page.
    Settings(faraday_settings::Model<'s>),
}

/// The sheets over it: the online app's and the vault area's.
pub enum Over<'s> {
    /// The online app's sheet.
    Online(faraday_online::Over<'s>),
    /// The vault area's sheet.
    Vaults(faraday_vaults::SheetModel<'s>),
}
