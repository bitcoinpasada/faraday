use faraday_organisms::row_details::RowDetailsModel;
use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::{SearchPress, SessionPress};
use faraday_templates::menu_page::{FindModel, MenuPageModel};

use crate::Press;

/// What `present` works out for the screen (04 §2): the menu page's model, whose search row
/// holds the field and whose sections are the first-run actions or, while words are typed, the
/// guide words found.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}

impl<'s> Model<'s> {
    /// The frame fills the session pane into the page, in the page's own press.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        self.page.fill_session(pane.map(Press::Session));
    }

    /// The frame fills the open row's details into the page, in the page's own press: they stand
    /// in the tile's place.
    pub fn fill_details(&mut self, details: RowDetailsModel<'s, SessionPress>) {
        self.page.fill_details(details, Press::Session);
    }

    /// The frame fills the one search into the page: its row on the small panel and, while words
    /// are typed, its results in the tile, in the page's own press.
    pub fn fill_find(&mut self, find: &FindModel<'s, SearchPress>) {
        self.page
            .fill_find(find, |p| Press::Session(SessionPress::Search(p)));
    }
}
