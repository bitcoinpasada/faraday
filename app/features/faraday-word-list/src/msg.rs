use faraday_kernel::{FrameSheet, Message};
use faraday_present::Pressed;

/// What the feature is told.
#[derive(Message)]
pub enum Msg {
    /// The press of a drawn hit on the sheet.
    Press(Press),
    /// Opens the sheet on list n of [`crate::LISTS`], with this word marked (by its place, from 0).
    Open(u8, Option<u16>),
    /// A character typed: the search field takes it, as the sheet is open.
    Typed(char),
    /// Backspace in the search.
    Erase,
    /// Escape, Back and the mouse's back button: the sheet is put away.
    Cancel,
    /// A key or the forward button the sheet takes and does nothing with: while it is up, no
    /// key reaches the page under it.
    Taken,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A frame sheet: the word list comes up (`Some`) or goes (`None`).
    Front(Option<FrameSheet>),
}

/// What a press on the sheet sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The tab of list n of [`crate::LISTS`].
    List(u8),
    /// A row: marks this word of the list on show.
    Mark(u16),
    /// The search field: the typing goes to it.
    Focus,
    /// Back, and the press beside the sheet.
    Close,
}
