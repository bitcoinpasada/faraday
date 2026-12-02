use faraday_kernel::Message;
use faraday_present::Pressed;

#[derive(Message)]
/// What the list's page sends.
pub enum Msg {
    /// A press on the page.
    Press(Press),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Begin Make a new wallet, from a list with no wallet.
    CreateWallet,
    /// Begin Restore an existing wallet, from a list with no wallet.
    RestoreWallet,
}

/// What a press on this feature's page sends.
#[derive(Debug, Clone, PartialEq, Pressed)]
pub enum Press {
    /// Show the wallet at this place in the list.
    Choose(usize),
    /// Make a new wallet.
    Make,
    /// Restore an existing wallet.
    Restore,
}
