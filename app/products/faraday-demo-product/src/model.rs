/// The page under the sheets: the online app's, or an owner's, which the product presents from
/// `Tops` (06 §4.2).
pub enum Body<'s> {
    Online(faraday_online::Body<'s>),
    Vaults(faraday_vaults::Model<'s>),
    Settings(faraday_settings::Model<'s>),
}

/// The sheets over it: the online app's and the vault area's.
pub enum Over<'s> {
    Online(faraday_online::Over<'s>),
    Vaults(faraday_vaults::SheetModel<'s>),
}

impl<'s> Body<'s> {
    /// The frame fills the session pane the session owner presents into the page that declares
    /// one; an owner's page (Settings, Vaults) has none.
    pub fn fill_session(
        &mut self,
        pane: faraday_organisms::session_pane::SessionPaneModel<'s, faraday_present::SessionPress>,
    ) {
        if let Body::Online(b) = self {
            b.fill_session(pane);
        }
    }
}
