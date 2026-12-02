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
    /// The strip sheet's model.
    Strip(Box<faraday_strip::Model<'s>>),
    /// The frame sheet's model.
    Frame(faraday_device::frame::FrameSheetModel<'s>),
}
