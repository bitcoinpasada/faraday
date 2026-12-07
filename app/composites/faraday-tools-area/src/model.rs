use core::marker::PhantomData;
use faraday_kernel::Never;
use faraday_organisms::row_details::RowDetailsModel;
use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::{SearchPress, SessionPress};
use faraday_templates::menu_page::{FindModel, MenuPageModel};

use crate::Press;

/// What `present` works out for the composite's own page: the Tools catalog on the menu page.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}

/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    /// Opens a tool of the catalog.
    Catalog(Box<Model<'s>>),
    /// The tools page's model.
    Tools(Box<faraday_calculators::Model<'s>>),
    /// The lightning page's model.
    Lightning(faraday_lightning::Model<'s>),
    /// The invoice page's model.
    Invoice(faraday_lightning::Model<'s>),
    /// The ots check page's model.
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

    /// The frame fills the open row's details into the catalog, in the page's own press: they stand
    /// in the tile's place.
    pub fn fill_details(&mut self, details: RowDetailsModel<'s, SessionPress>) {
        if let Body::Catalog(m) = self {
            m.page.fill_details(details, Press::Session);
        }
    }

    /// The frame's navigation holds the page side by side (`MenuPageModel::stand_apart`).
    pub fn stand_apart(&mut self) {
        if let Body::Catalog(m) = self {
            m.page.stand_apart();
        }
    }

    /// The frame fills the one search into the page: its row on the small panel and, while words
    /// are typed, its results in the tile, in the page's own press.
    pub fn fill_find(&mut self, find: &FindModel<'s, SearchPress>) {
        if let Body::Catalog(m) = self {
            m.page
                .fill_find(find, |p| Press::Session(SessionPress::Search(p)));
        }
    }
}
