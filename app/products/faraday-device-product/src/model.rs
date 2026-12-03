use faraday_device::frame::FrameSheetModel;

/// The page under the sheets (06 §4.2).
pub enum Body<'s> {
    Device(Box<faraday_device::Body<'s>>),
    Vaults(faraday_vaults::Model<'s>),
    Settings(faraday_settings::Model<'s>),
    SelfTestFailed(faraday_device::FailedModel<'s>),
}

/// The sheets over it (06 §4.2).
pub enum Over<'s> {
    Device(faraday_device::Over<'s>),
    Vaults(faraday_vaults::SheetModel<'s>),
    Frame(FrameSheetModel<'s>),
}

impl<'s> Body<'s> {
    /// The frame fills the session pane the session owner presents into the page that declares
    /// one; Settings' page declares it, Vaults' does not yet.
    pub fn fill_session(
        &mut self,
        pane: faraday_organisms::session_pane::SessionPaneModel<'s, faraday_present::SessionPress>,
    ) {
        match self {
            Body::Device(b) => b.fill_session(pane),
            Body::Settings(m) => m.fill_session(pane),
            Body::Vaults(_) | Body::SelfTestFailed(_) => {}
        }
    }

    /// The frame fills the one search into the page that declares it.
    pub fn fill_find(
        &mut self,
        find: &faraday_templates::menu_page::FindModel<'s, faraday_present::SearchPress>,
    ) {
        match self {
            Body::Device(b) => b.fill_find(find),
            Body::Settings(m) => m.fill_find(find),
            Body::Vaults(_) | Body::SelfTestFailed(_) => {}
        }
    }
}
