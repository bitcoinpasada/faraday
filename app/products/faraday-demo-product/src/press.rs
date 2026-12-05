use faraday_organisms::Pressed;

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
}
