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
