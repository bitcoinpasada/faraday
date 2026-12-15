use faraday_present::ScreenModel;

use crate::Press;

/// The page under the sheets: the Starter's own, or the Demo's whole screen (06 §4.2).
#[expect(
    clippy::large_enum_variant,
    reason = "the Starter's own page and sheet are the product's real types; a value is moved once"
)]
pub enum Body<'s> {
    /// The Starter's page.
    Starter(faraday_starter::Body<'s>),
    /// A page of Faraday Demo.
    Demo(Box<DemoScreen<'s>>),
}

/// The sheets over it (06 §4.2).
#[expect(
    clippy::large_enum_variant,
    reason = "the Starter's own page and sheet are the product's real types; a value is moved once"
)]
pub enum Over<'s> {
    /// The Starter's sheet.
    Starter(faraday_starter::Over<'s>),
    /// The frame's sheet.
    Frame(faraday_online::FrameSheetModel<'s>),
}

/// The Demo's whole screen under the Starter's bar, in the product's presses.
pub type DemoScreen<'s> = ScreenModel<'s, DemoBody<'s>, DemoOver<'s>, Press>;

/// The Demo's page: the online app's, or an owner's, which the product presents (06 §4.2).
pub enum DemoBody<'s> {
    /// The online app's page.
    Online(faraday_online::Body<'s>),
    /// The vault area's page.
    Vaults(faraday_vaults::Model<'s>),
    /// The Settings page.
    Settings(faraday_settings::Model<'s>),
}

/// The Demo's sheets: the online app's and the vault area's.
pub enum DemoOver<'s> {
    /// The online app's sheet.
    Online(faraday_online::Over<'s>),
    /// The vault area's sheet.
    Vaults(faraday_vaults::SheetModel<'s>),
}

impl<'s> DemoBody<'s> {
    /// The frame fills the session pane the session owner presents into the page that declares
    /// one; Settings' page and Vaults' list declare it.
    pub fn fill_session(
        &mut self,
        pane: faraday_organisms::session_pane::SessionPaneModel<'s, faraday_present::SessionPress>,
    ) {
        match self {
            DemoBody::Online(b) => b.fill_session(pane),
            DemoBody::Settings(m) => m.fill_session(pane),
            DemoBody::Vaults(m) => m.fill_session(pane),
        }
    }

    /// The frame fills the one search into the page that declares it.
    pub fn fill_find(
        &mut self,
        find: &faraday_templates::menu_page::FindModel<'s, faraday_present::SearchPress>,
    ) {
        match self {
            DemoBody::Online(b) => b.fill_find(find),
            DemoBody::Settings(m) => m.fill_find(find),
            DemoBody::Vaults(m) => m.fill_find(find),
        }
    }
}
