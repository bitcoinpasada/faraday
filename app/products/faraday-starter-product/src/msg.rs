use faraday_kernel::{FrameSheet, Message};
use faraday_port::system::Reason;
use faraday_present::Pressed;

/// The messages of the Starter product.
#[derive(Message)]
pub enum Msg {
    /// A message for the Starter.
    Starter(faraday_starter::Msg),
    /// A press on the Starter.
    Press(faraday_starter::Press),
    /// The composite asks for one of its pages; Faraday Demo's prepares its sticks first, then
    /// opens the lock scope (06 §2).
    Open(faraday_starter::Page),
    /// A frame sheet comes up, or with `None` the top one is put away (06 §4.4).
    Front(Option<FrameSheet>),
    /// A frame sheet is taken out of the stack, whatever is over it.
    TakeOut(FrameSheet),
    /// A child turned the camera on or off (06 §6.2).
    Camera(bool),
    /// Back: the top sheet is put away, else the page behind is shown.
    Back,
    /// Forward: the page Back left is shown again.
    Forward,
    /// A child's task ended: the page it was begun from is shown (06 §4.3).
    Leave,
    /// Whether the Demo's sticks were prepared: on `Ok` the lock scope opens.
    #[withheld]
    Sticks(Result<(), Reason>),
    /// The window's close: the Starter ends.
    Close,
}

impl From<faraday_starter::Press> for Msg {
    fn from(press: faraday_starter::Press) -> Msg {
        Msg::Press(press)
    }
}

/// One variant per top state's press (`Root::Press`, 06 §4.2).
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the Settings page.
    Settings(faraday_settings::Press),
    /// A press on the session pane.
    Session(faraday_session::Press),
    /// A press in the vault area.
    Vaults(faraday_vaults::Press),
    /// A press in the online app.
    App(faraday_online::Press),
    /// A press on the Starter outside Demo.
    Outside(faraday_starter::Press),
}
