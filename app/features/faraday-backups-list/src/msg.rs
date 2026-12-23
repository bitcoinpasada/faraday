use faraday_kernel::{FileId, Message, WalletId};
use faraday_plan::At;
use faraday_present::Pressed;
use faraday_text::Text;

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
    /// Open this wallet's card.
    OpenWallet(WalletId),
    /// Begin this wallet's backup, or take up the one left part way.
    BackUp {
        /// The wallet.
        wallet: WalletId,
        /// Its backup was left part way.
        part_way: bool,
    },
    /// Open what makes this place of the wallet's backup: its item of the checklist, where one is
    /// made, else Back up.
    Place(WalletId, At),
    /// Unlock the vault of this file of Files, by its name, and come back here.
    Unlock(FileId, Text),
    /// Show the vaults: the one to unlock has no file in Files.
    Vaults,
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
    /// Open the wallet.
    Open(WalletId),
    /// Back up the wallet, or Continue.
    BackUp(WalletId),
    /// A place of the wallet's backup.
    Place(WalletId, At),
    /// Unlock the vault that holds the wallet: its file, where Files has one, and its name.
    Unlock(Option<FileId>, Text),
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
            Press::Open(w) => f.debug_tuple(stringify!(Open)).field(w).finish(),
            Press::BackUp(w) => f.debug_tuple(stringify!(BackUp)).field(w).finish(),
            Press::Place(w, at) => f.debug_tuple(stringify!(Place)).field(w).field(at).finish(),
            Press::Unlock(file, _) => f.debug_tuple(stringify!(Unlock)).field(file).finish(),
        }
    }
}
