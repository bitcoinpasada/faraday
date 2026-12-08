use faraday_kernel::Message;
use faraday_kernel::settings::Appearance;
use faraday_present::Pressed;

use crate::Page;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// The parent shows one of the feature's pages.
    Show(Page),
    /// The settings owner set the appearance chosen.
    Set,
    /// The settings file's answer to keeping the text size: kept while the Starter is installed,
    /// not kept on a run without installing (`Failure::Unsupported`). Nothing waits on it.
    Kept(bool),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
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
pub enum Press {
    /// A theme chip, a mode, a contrast or a text size: the appearance it makes.
    Choose(Appearance),
}
