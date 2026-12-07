use faraday_kernel::Message;
use faraday_present::Pressed;

/// The messages of the Starter product.
#[derive(Message)]
pub enum Msg {
    /// A message for the Starter.
    Starter(faraday_starter::Msg),
    /// A press on the Starter.
    Press(faraday_starter::Press),
}

impl From<faraday_starter::Press> for Msg {
    fn from(_press: faraday_starter::Press) -> Msg {
        todo!()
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
