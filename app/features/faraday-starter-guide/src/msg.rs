use faraday_kernel::Message;
use faraday_port::Text;
use faraday_present::Pressed;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// A page's link opens the guide page of this place (`starter-home`, `secure-boot-bitlocker`).
    Show(Text),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A guide page's row, by its place in [`crate::PLACES`].
    Open(u8),
    /// Close the page open, back to the list.
    Close,
}
