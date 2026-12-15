use faraday_kernel::{Message, WalletId};
use faraday_port::Text;
use faraday_present::Pressed;

use faraday_plan::Item;

use crate::{Order, PublicFile};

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
    /// Back up's checklist asks for a wallet's sheets or public files (its **Make it** and
    /// **Make them**).
    Checklist(Order),
    /// A worker made the files of the checklist's item for a wallet: the files, by name, and what
    /// the making said where it refused.
    Listed(WalletId, Item, Vec<(String, Vec<u8>)>, Option<String>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The files of the checklist's item `item` for a wallet went to the Outbox under these
    /// names: Back up reads its item done once each is there.
    Listed {
        /// The wallet.
        wallet: WalletId,
        /// The checklist's item.
        item: Item,
        /// The files' names.
        names: Vec<Text>,
    },
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Make the files of this kind for the wallet.
    Make(PublicFile),
    /// Put the sheet away.
    Close,
}
