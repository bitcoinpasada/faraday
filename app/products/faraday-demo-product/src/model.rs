use faraday_kernel::{Show, View};
use faraday_present::Present;
use faraday_present::aids::{Aids, Hands};

use crate::Press;

/// The page under the sheets: the online app's, or an owner's, which the product presents from
/// `Tops` (06 §4.2).
pub enum Body<'s> {
    /// The online app's page.
    Online(faraday_online::Body<'s>),
    /// The vault area's page.
    Vaults(faraday_vaults::Model<'s>),
    /// The Settings page.
    Settings(faraday_settings::Model<'s>),
}

/// The sheets over it: the online app's and the vault area's, and the strip along the foot.
pub enum Over<'s> {
    /// The online app's sheet.
    Online(faraday_online::Over<'s>),
    /// The vault area's sheet.
    Vaults(faraday_vaults::SheetModel<'s>),
    /// The strip along the window's foot, holding the aids of what the root shows (its top
    /// sheet, else its page, an owner's included), and the Samples sheet over the page while it
    /// is open.
    Strip(Box<faraday_strip::Hosted<'s, Press>>),
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Online(body) => body.aids(view, show).lifted(Press::App),
            Body::Vaults(model) => model.aids(view, show).lifted(Press::Vaults),
            Body::Settings(model) => {
                <faraday_settings::Settings as Present>::aids(model, view, show)
                    .lifted(Press::Settings)
            }
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::Online(sheet) => sheet.aids(view, show).lifted(Press::App),
            Over::Vaults(sheet) => sheet.aids(view, show).lifted(Press::Vaults),
            // The strip holds the aids of what is on show and hands none of its own.
            Over::Strip(strip) => Aids::of_no_page(&**strip),
        }
    }
}

impl<'s> Body<'s> {
    /// The frame fills the session pane the session owner presents into the page that declares
    /// one; Settings' page and Vaults' list declare it.
    pub fn fill_session(
        &mut self,
        pane: faraday_organisms::session_pane::SessionPaneModel<'s, faraday_present::SessionPress>,
    ) {
        match self {
            Body::Online(b) => b.fill_session(pane),
            Body::Settings(m) => m.fill_session(pane),
            Body::Vaults(m) => m.fill_session(pane),
        }
    }

    /// The frame fills the open row's details into the page that shows the session pane.
    pub fn fill_details(
        &mut self,
        details: faraday_organisms::row_details::RowDetailsModel<'s, faraday_present::SessionPress>,
    ) {
        match self {
            Body::Online(b) => b.fill_details(details),
            Body::Vaults(m) => m.fill_details(details),
            Body::Settings(_) => {}
        }
    }

    /// The frame fills the one search into the page that declares it.
    pub fn fill_find(
        &mut self,
        find: &faraday_templates::menu_page::FindModel<'s, faraday_present::SearchPress>,
    ) {
        match self {
            Body::Online(b) => b.fill_find(find),
            Body::Settings(m) => m.fill_find(find),
            Body::Vaults(m) => m.fill_find(find),
        }
    }
}
