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
    /// one; an owner's page (Settings, Vaults) has none.
    pub fn fill_session(
        &mut self,
        pane: faraday_organisms::session_pane::SessionPaneModel<'s, faraday_present::SessionPress>,
    ) {
        if let Body::Device(b) = self {
            b.fill_session(pane);
        }
    }
}
