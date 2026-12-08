use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::SessionPress;

/// The page under the sheets: one variant per page this composite presents. An owner's page is
/// the product's to present (06 §4.2), so it has no variant here.
pub enum Body<'s> {
    /// The device page's model.
    Device(Box<faraday_device::Body<'s>>),
    /// The transfer page's model.
    Transfer(faraday_transfer::Model<'s>),
    /// The self test failed page's model.
    SelfTestFailed(faraday_device::FailedModel<'s>),
}

/// The sheets over a page.
pub enum Over<'s> {
    /// The device sheet's model.
    Device(faraday_device::Over<'s>),
    /// The strip along the window's foot, holding the aids of the page or sheet on show, and the
    /// Samples sheet over the page while it is open.
    Strip(Box<faraday_strip::Hosted<'s, crate::Press>>),
    /// The frame sheet's model.
    Frame(faraday_device::frame::FrameSheetModel<'s>),
}

impl<'s> Body<'s> {
    /// The frame fills the session pane into the page that declares one.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        if let Body::Device(b) = self {
            b.fill_session(pane);
        }
    }

    /// The frame fills the one search into the page that declares it.
    pub fn fill_find(
        &mut self,
        find: &faraday_templates::menu_page::FindModel<'s, faraday_present::SearchPress>,
    ) {
        if let Body::Device(b) = self {
            b.fill_find(find);
        }
    }
}
