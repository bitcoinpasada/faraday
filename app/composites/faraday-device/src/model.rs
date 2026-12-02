/// The page under the sheets: one variant per child's page.
pub enum Body<'s> {
    /// The Home page.
    Home(Box<faraday_home::Model<'s>>),
    /// A page of the keys area.
    Keys(Box<faraday_keys_area::Body<'s>>),
    /// A page of the wallets area.
    Wallets(Box<faraday_wallets_area::Body<'s>>),
    /// A page of the signing area.
    Signing(faraday_signing_area::Body<'s>),
    /// A page of the checks area.
    Checks(faraday_checks_area::Body<'s>),
    /// A page of the tools area.
    Tools(faraday_tools_area::Body<'s>),
    /// A page of the files area.
    Files(faraday_files_area::Body<'s>),
}

/// The sheets over a page: the scan feature's and each area's.
pub enum Over<'s> {
    /// The scan feature's sheet.
    Scan(faraday_scan::Model<'s>),
    /// A sheet of the keys area.
    Keys(faraday_keys_area::Over<'s>),
    /// A sheet of the wallets area.
    Wallets(faraday_wallets_area::Over<'s>),
    /// A sheet of the signing area.
    Signing(faraday_signing_area::Over<'s>),
    /// A sheet of the checks area.
    Checks(faraday_checks_area::Over<'s>),
    /// A sheet of the tools area.
    Tools(faraday_tools_area::Over<'s>),
    /// A sheet of the files area.
    Files(faraday_files_area::Over<'s>),
    /// The Published words caution, over whatever page is open.
    Published(faraday_organisms::sheet::DialogModel<'s, crate::Press>),
    /// The Secret out sheet, or the ask for the hold that saves its secret unprotected.
    Secrets(Box<faraday_organisms::sheet::DialogModel<'s, crate::Press>>),
}
