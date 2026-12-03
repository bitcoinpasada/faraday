use core::marker::PhantomData;
use faraday_kernel::Never;
use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::SessionPress;
use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the composite's own page: the Tools catalog on the menu page.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}

/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    Catalog(Box<Model<'s>>),
    Tools(Box<faraday_calculators::Model<'s>>),
    Lightning(faraday_lightning::Model<'s>),
    Invoice(faraday_lightning::Model<'s>),
    OtsCheck(Box<faraday_ots_check::Model<'s>>),
}

/// The sheets over a page.
pub enum Over<'s> {
    #[doc(hidden)]
    None(Never, PhantomData<&'s ()>),
}

impl<'s> Body<'s> {
    /// The frame fills the session pane into the page that declares one, in the page's own press;
    /// a page of a child has none.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        if let Body::Catalog(m) = self {
            m.page.fill_session(pane.map(Press::Session));
        }
    }
}
