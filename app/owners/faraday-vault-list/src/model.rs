use faraday_organisms::row_details::RowDetailsModel;
use faraday_organisms::session_pane::SessionPaneModel;
use faraday_present::{PressOf, SearchPress, SessionPress};
use faraday_templates::flow::FlowModel;
use faraday_templates::menu_page::{FindModel, MenuPageModel};

use crate::{NewVault, Press};

/// What `present` works out for the screen (04 §2): the list on the menu page container, or Make
/// a new vault's step-flow model (04 §5). Boxed: both are large.
pub enum Model<'s> {
    /// The list of vault files and Make a new vault, with its panes.
    List(Box<MenuPageModel<'s, Press>>),
    /// Make a new vault, drawn by the step-flow template.
    Create(Box<FlowModel<'s, PressOf<NewVault>>>),
}

impl<'s> Model<'s> {
    /// The frame fills the session pane into the list's page, in the page's own press; Make a
    /// new vault has none.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        if let Model::List(page) = self {
            page.fill_session(pane.map(Press::Session));
        }
    }

    /// The frame fills the open row's details into the list's page, in the page's own press.
    pub fn fill_details(&mut self, details: RowDetailsModel<'s, SessionPress>) {
        if let Model::List(page) = self {
            page.fill_details(details, Press::Session);
        }
    }

    /// The frame fills the one search into the list's page, in the page's own press.
    pub fn fill_find(&mut self, find: &FindModel<'s, SearchPress>) {
        if let Model::List(page) = self {
            page.fill_find(find, |p| Press::Session(SessionPress::Search(p)));
        }
    }

    /// Whether the list is the page shown (the one search has its place there).
    #[must_use]
    pub fn is_list(&self) -> bool {
        matches!(self, Model::List(_))
    }
}
