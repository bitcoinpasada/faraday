use faraday_kernel::{CodeOf, Message, PublicCode, SecretOut, WalletId};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;

use faraday_plan::Item;

use crate::{CodeRow, Order, PublicFile};

/// A wallet's files as a worker made them, for the Outbox. Everything is public.
#[derive(Default)]
pub struct Ready {
    /// The files, by name.
    pub(crate) files: Vec<(String, Vec<u8>)>, // public text: a public file's name
    /// The labelled pictures: the codes of one text each, by name.
    pub(crate) pictures: Vec<Vec<(Text, Bytes)>>,
    /// The account key files, by name.
    pub(crate) keys: Vec<(String, Vec<u8>)>, // public text: an account key file's name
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

/// What a key's details ask of the account key of a wallet's key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyOut {
    /// Show it as a code on the QR sheet.
    Code,
    /// Put its file in the Outbox.
    File,
}

/// What a worker made of a row's code.
pub enum Coded {
    /// The code, to show.
    Show(Box<PublicCode>),
    /// Its labelled picture, by name.
    Picture(Text, Bytes),
    /// Why there is no picture.
    Said(Text),
    /// The wallet has no such file.
    Nothing,
}

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// The wallet's Public files sheet opens (the wallets composite sends it from the wallet).
    Open(WalletId),
    /// A key's details' **Show xpub QR** or **Xpub file**: the account key of the key (by its
    /// fingerprint) of the wallet, shown as a code or put in the Outbox, with no sheet.
    OfKey(WalletId, [u8; 4], KeyOut),
    /// A worker made the files of `what` for a wallet: the files, by name, and what the making
    /// said where it refused.
    Made(WalletId, PublicFile, Ready, Option<Text>),
    /// A worker made the code of a row for a wallet, or its picture.
    Coded(WalletId, CodeRow, Coded),
    /// The session answered a file put in the Outbox: its name and whether it was put.
    Put(Text, bool),
    /// Back up's checklist asks for a wallet's sheets or public files (its **Make it** and
    /// **Make them**).
    Checklist(Order),
    /// A worker made the files of the checklist's item for a wallet: the files, by name, and what
    /// the making said where it refused.
    Listed(WalletId, Item, Ready, Option<Text>),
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
    /// The wallet's descriptor to show as a code on the QR sheet.
    Code(CodeOf, Text),
    /// A public text to show as a code on the QR sheet, in its own words.
    PublicCode(Box<PublicCode>),
    /// The `sp()` descriptor, which carries the scan key, for the Secret out sheet.
    Secret(Box<SecretOut>),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Make the files of this kind for the wallet.
    Make(PublicFile),
    /// Make the file of a key loaded here: its account key or its signed record.
    Key(CodeRow),
    /// Show a row's code.
    Show(CodeRow),
    /// Keep a row's code as a labelled picture.
    Png(CodeRow),
    /// Show the files under More options.
    More,
    /// Put the sheet away.
    Close,
}
