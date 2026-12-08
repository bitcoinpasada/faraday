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

impl<'s> Body<'s> {
    /// The frame fills the session pane the session owner presents into the page that declares
    /// one; Settings' page and Vaults' list declare it.
    pub fn fill_session(
        &mut self,
        pane: faraday_organisms::session_pane::SessionPaneModel<'s, faraday_present::SessionPress>,
    ) {
        match self {
            Body::Online(b) => b.fill_session(pane),
            Body::Settings(m) => m.fill_session(pane),
            Body::Vaults(m) => m.fill_session(pane),
        }
    }

    /// The frame fills the one search into the page that declares it.
    pub fn fill_find(
        &mut self,
        find: &faraday_templates::menu_page::FindModel<'s, faraday_present::SearchPress>,
    ) {
        match self {
            Body::Online(b) => b.fill_find(find),
            Body::Settings(m) => m.fill_find(find),
            Body::Vaults(m) => m.fill_find(find),
        }
    }
}
