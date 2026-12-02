use faraday_kernel::Message;
use faraday_present::Pressed;

use crate::Page;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
}

impl From<Press> for Msg {
    fn from(_press: Press) -> Msg {
        todo!()
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {}
