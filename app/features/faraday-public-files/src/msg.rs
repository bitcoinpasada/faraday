use faraday_kernel::{Message, WalletId};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;

use faraday_plan::Item;

use crate::{Order, PublicFile};

/// A wallet's files as a worker made them, for the Outbox. Everything is public.
#[derive(Default)]
pub struct Ready {
    /// The files, by name.
    pub(crate) files: Vec<(String, Vec<u8>)>,
    /// The labelled pictures: the codes of one text each, by name.
    pub(crate) pictures: Vec<Vec<(Text, Bytes)>>,
    /// The account key files, by name.
    pub(crate) keys: Vec<(String, Vec<u8>)>,
}

impl Ready {
    /// Whether nothing was made.
    pub(crate) fn is_empty(&self) -> bool {
        self.files.is_empty() && self.pictures.is_empty() && self.keys.is_empty()
    }

    /// The files' names, in the order they go out.
    pub(crate) fn names(&self) -> Vec<Text> {
        self.files
            .iter()
            .map(|(n, _)| Text::of(n))
            .chain(self.pictures.iter().flatten().map(|(n, _)| n.clone()))
            .chain(self.keys.iter().map(|(n, _)| Text::of(n)))
            .collect()
    }
}

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// The wallet's Public files sheet opens (the wallets composite sends it from the wallet).
    Open(WalletId),
    /// A worker made the files of `what` for a wallet: the files, by name, and what the making
    /// said where it refused.
    Made(WalletId, PublicFile, Ready, Option<String>),
    /// The session answered a file put in the Outbox: its name and whether it was put.
    Put(Text, bool),
    /// Back up's checklist asks for a wallet's sheets or public files (its **Make it** and
    /// **Make them**).
    Checklist(Order),
    /// A worker made the files of the checklist's item for a wallet: the files, by name, and what
    /// the making said where it refused.
    Listed(WalletId, Item, Ready, Option<String>),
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
