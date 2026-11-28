use faraday_organisms::session_pane::SessionPaneModel;

use crate::Press;

/// What `present` works out for the screen (04 §2): the session pane, as the frame places it.
pub struct Model<'s> {
    pub(crate) pane: SessionPaneModel<'s, Press>,
}
