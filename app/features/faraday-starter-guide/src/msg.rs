use faraday_kernel::{FrameSheet, Message};
use faraday_port::Text;
use faraday_present::Pressed;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's or the sheet's controls.
    Press(Press),
    /// A link on a page opens the reading sheet at this guide: a start guide by its id
    /// (`secure-boot-bitlocker`, `maker-dell`), or a page of the Starter's own guide by its place
    /// (`starter-home`).
    Show(Text),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The reading sheet comes up, or with `None` the top sheet is put away (06 §4.4).
    Front(Option<FrameSheet>),
    /// The reading sheet goes away, whatever is over it.
    TakeOut(FrameSheet),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A row of the Guide destination: the reading sheet opens at that guide, by its id or place.
    Read(Text),
    /// Done, on the reading sheet: it closes.
    Close,
}
