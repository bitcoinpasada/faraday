use faraday_kernel::{Message, WalletId};
use faraday_port::Text;
use faraday_present::Pressed;

use crate::PublicFile;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// The wallet's Public files sheet opens (the wallets composite sends it from the wallet).
    Open(WalletId),
    /// A worker made the files of `what` for a wallet: the files, by name, and what the making
    /// said where it refused.
    Made(WalletId, PublicFile, Vec<(String, Vec<u8>)>, Option<String>),
    /// The session answered a file put in the Outbox: its name and whether it was put.
    Put(Text, bool),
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
    /// Make the files of this kind for the wallet.
    Make(PublicFile),
    /// Put the sheet away.
    Close,
}
