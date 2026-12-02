use faraday_organisms::session_pane::SessionPaneModel;
use faraday_organisms::sheet::DialogModel;
use faraday_present::SessionPress;
use faraday_templates::menu_page::MenuPageModel;

use crate::Press;

/// What `present` works out for the Files page: the menu page's model, whose sections are the
/// files waiting for the stick and the files that came from it.
pub struct Model<'s> {
    pub(crate) page: MenuPageModel<'s, Press>,
}

impl<'s> Model<'s> {
    /// The frame fills the session pane into the page, in the page's own press.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        self.page.fill_session(pane.map(Press::Session));
    }
}

/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    Files(Box<Model<'s>>),
    /// A stick is in: the visit's page, In Faraday beside the stick's files.
    Visit(Box<faraday_stick_visit::Model<'s>>),
}

/// The sheets over a page: the file menu, the Rename popup or the Details sheet of a file, which
/// are never up together; and the Delete files or Zeroing sheet of zeroing. A child's sheet (the
/// boot import's, a stick visit's) is added by the ticket that builds the child.
pub enum Over<'s> {
    File(DialogModel<'s, Press>),
    Zeroing(faraday_zeroing::Model<'s>),
}

impl<'s> Body<'s> {
    /// The frame fills the session pane into the Files page; a stick visit's page has its own
    /// panes (the visit's), and none for the session.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, SessionPress>) {
        if let Body::Files(m) = self {
            m.fill_session(pane);
        }
    }
}
