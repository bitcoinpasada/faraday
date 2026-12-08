use faraday_device::frame::FrameSheetModel;

/// The page under the sheets (06 §4.2).
pub enum Body<'s> {
    /// The device's page.
    Device(Box<faraday_device::Body<'s>>),
    /// The vault area's page.
    Vaults(faraday_vaults::Model<'s>),
    /// The Settings page.
    Settings(faraday_settings::Model<'s>),
    /// The page that tells the self-test failed.
    SelfTestFailed(faraday_device::FailedModel<'s>),
}

/// The sheets over it (06 §4.2).
pub enum Over<'s> {
    /// The device's sheet.
    Device(faraday_device::Over<'s>),
    /// The vault area's sheet.
    Vaults(faraday_vaults::SheetModel<'s>),
    /// The frame's sheet.
    Frame(FrameSheetModel<'s>),
}

impl<'s> Body<'s> {
    /// The frame fills the session pane the session owner presents into the page that declares
    /// one; Settings' and Vaults' list declare it.
    pub fn fill_session(
        &mut self,
        pane: faraday_organisms::session_pane::SessionPaneModel<'s, faraday_present::SessionPress>,
    ) {
        match self {
            Body::Device(b) => b.fill_session(pane),
            Body::Settings(m) => m.fill_session(pane),
            Body::Vaults(m) => m.fill_session(pane),
            Body::SelfTestFailed(_) => {}
        }
    }

    /// The frame fills the open row's details into the page of the device that shows the pane.
    pub fn fill_details(
        &mut self,
        details: faraday_organisms::row_details::RowDetailsModel<'s, faraday_present::SessionPress>,
    ) {
        match self {
            Body::Device(b) => b.fill_details(details),
            Body::Vaults(m) => m.fill_details(details),
            Body::Settings(_) | Body::SelfTestFailed(_) => {}
        }
    }

    /// The frame's navigation holds the page side by side: a page of the device that stacks
    /// stands beside the pane.
    pub fn stand_apart(&mut self) {
        if let Body::Device(b) = self {
            b.stand_apart();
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
            Body::Vaults(m) => m.fill_find(find),
            Body::SelfTestFailed(_) => {}
        }
    }
}
