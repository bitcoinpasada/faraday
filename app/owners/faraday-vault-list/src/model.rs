use faraday_organisms::content::Block;
use faraday_organisms::row_details::RowDetailsModel;
use faraday_organisms::session_pane::{RowMark, SessionPaneModel};
use faraday_present::{PressOf, SearchPress, SessionPress};
use faraday_templates::flow::FlowModel;
use faraday_templates::menu_page::{FindModel, MenuPageModel};

use crate::{NewVault, Press};

/// What `present` works out for the screen (04 §2): the list on the menu page container, or Make
/// a new vault's step-flow model (04 §5). Boxed: both are large.
pub enum Model<'s> {
    /// The list of vault files and Make a new vault, with its panes, and the vault marks of the
    /// pane's rows by each row's press (none unless exactly one vault is open).
    List(
        Box<MenuPageModel<'s, Press>>,
        Vec<(Press, RowMark<'s, Press>)>,
    ),
    /// Make a new vault, drawn by the step-flow template.
    Create(Box<FlowModel<'s, PressOf<NewVault>>>),
}

impl<'s> Model<'s> {
    /// The vault composite fills the dice entry's blocks into Make a new vault's card, under the
    /// passphrase they are rolled for (`main`'s `dice_panel`); the list has none.
    #[must_use]
    pub fn with_dice(mut self, blocks: Vec<Block<'s, PressOf<NewVault>>>) -> Self {
        if let Model::Create(flow) = &mut self {
            flow.fill_card(|b| matches!(b, Block::Pass(_)), blocks);
        }
        self
    }

    /// The frame fills the session pane into the list's page, in the page's own press, its rows
    /// carrying the vault marks; Make a new vault has none.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        if let Model::List(page, marks) = self {
            let pane = pane.map(Press::Session);
            let pane = if marks.is_empty() {
                pane
            } else {
                pane.marking(|p| marks.iter().find(|(m, _)| m == p).map(|(_, r)| r.clone()))
            };
            page.fill_session(pane);
        }
    }

    /// The frame fills the open row's details into the list's page, in the page's own press.
    pub fn fill_details(&mut self, details: RowDetailsModel<'s, SessionPress>) {
        if let Model::List(page, _) = self {
            page.fill_details(details, Press::Session);
        }
    }

    /// The frame fills the one search into the list's page, in the page's own press.
    pub fn fill_find(&mut self, find: &FindModel<'s, SearchPress>) {
        if let Model::List(page, _) = self {
            page.fill_find(find, |p| Press::Session(SessionPress::Search(p)));
        }
    }

    /// Whether the list is the page shown (the one search has its place there).
    #[must_use]
    pub fn is_list(&self) -> bool {
        matches!(self, Model::List(..))
    }
}
