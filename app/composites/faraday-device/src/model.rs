use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::SessionPress;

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

impl<'s> Body<'s> {
    /// The frame fills the session pane into the page that declares one (Home, Tools, Check, Wallets), in
    /// the page's own press.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        match self {
            Body::Home(m) => m.fill_session(pane),
            Body::Checks(b) => b.fill_session(pane),
            Body::Tools(b) => b.fill_session(pane),
            Body::Wallets(b) => b.fill_session(pane),
            Body::Keys(_) | Body::Signing(_) | Body::Files(_) => {}
        }
    }

    /// The frame fills the open row's details into the page that shows the session pane: Home,
    /// Check, Tools and Wallets.
    pub fn fill_details(
        &mut self,
        details: faraday_organisms::row_details::RowDetailsModel<'s, SessionPress>,
    ) {
        match self {
            Body::Home(m) => m.fill_details(details),
            Body::Checks(b) => b.fill_details(details),
            Body::Tools(b) => b.fill_details(details),
            Body::Wallets(b) => b.fill_details(details),
            Body::Keys(_) | Body::Signing(_) | Body::Files(_) => {}
        }
    }

    /// The frame's navigation holds the page side by side: Tools and Check, the pages that
    /// stack, stand beside the pane.
    pub fn stand_apart(&mut self) {
        match self {
            Body::Checks(b) => b.stand_apart(),
            Body::Tools(b) => b.stand_apart(),
            Body::Home(_)
            | Body::Wallets(_)
            | Body::Keys(_)
            | Body::Signing(_)
            | Body::Files(_) => {}
        }
    }

    /// The frame fills the one search into the page that declares it.
    pub fn fill_find(
        &mut self,
        find: &faraday_templates::menu_page::FindModel<'s, faraday_present::SearchPress>,
    ) {
        match self {
            Body::Home(m) => m.fill_find(find),
            Body::Checks(b) => b.fill_find(find),
            Body::Tools(b) => b.fill_find(find),
            Body::Wallets(b) => b.fill_find(find),
            Body::Keys(_) | Body::Signing(_) | Body::Files(_) => {}
        }
    }
}
