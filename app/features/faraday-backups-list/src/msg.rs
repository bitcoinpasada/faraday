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
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Show the wallet at this place in the list: its detail replaces the list in the menu pane.
    Choose(usize),
    /// Back from a wallet's detail to the list (the top bar's Back and Escape, and the Back in
    /// the detail).
    Close,
    /// A press on a row of the session pane at the page's left, which the frame fills in; the
    /// page answers none (the root routes it to the feature that owns what the row names).
    Session(faraday_present::SessionPress),
    /// Make a new wallet.
    Make,
    /// Restore an existing wallet.
    Restore,
}

/// A session row's press is named by the row alone: the pane's own press has no `Debug`.
impl core::fmt::Debug for Press {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Press::Choose(k) => f.debug_tuple(stringify!(Choose)).field(k).finish(),
            Press::Close => f.write_str(stringify!(Close)),
            Press::Session(_) => f.write_str("Session(..)"),
            Press::Make => f.write_str(stringify!(Make)),
            Press::Restore => f.write_str(stringify!(Restore)),
        }
    }
}
