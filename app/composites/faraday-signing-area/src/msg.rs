use faraday_kernel::{CodeOf, Ending, Message, ScanFor, WalletId};
use faraday_port::event::Key;
use faraday_present::{FlowPress, Pressed};
use faraday_text::secret::SecretText;

use crate::Page;

/// A message the area's update takes.
#[derive(Message)]
pub enum Msg {
    /// A message from the spend page.
    Spend(faraday_spend::Msg),
    /// Withheld: Decode's own message carries the typed text, the clipboard's and a scan's.
    #[withheld]
    Decode(faraday_decode::Msg),
    /// A message from the messages page.
    Messages(faraday_messages::Msg),
    /// A press on a drawn hit.
    Press(Press),
    /// Decode asked for a scan: the answer comes back to it.
    DecodeAsked(ScanFor),
    /// Sign a message or Check a signed message asked for a scan: the answer comes back to it.
    Asked(ScanFor),
    /// Spend's Collect asked for a scan of another device's copy: the answer comes back to it.
    SpendAsked(ScanFor),
    /// The camera's answer to the scan in flight.
    #[withheld]
    Scanned(SecretText),
    /// The camera's answer to the scan in flight, a whole code that is no UTF-8 (a binary PSBT,
    /// or a UR or BBQr PSBT assembled to its bytes): only Decode's scan takes one.
    #[withheld]
    ScannedCode(faraday_port::bytes::Bytes),
    /// A page of the area is opened: the opener sends this beside `Out::Open`'s page. Sign a
    /// message begins afresh on it; Check a signed message stands as it was left.
    Show(Page),
    /// A key typed on a page of the area: the page's feature takes it for its field.
    #[withheld]
    Key(Page, Key),
    /// A page of the area was left (A13): its flows drop what they held.
    Left,
    /// Decode opens on this file (the Nonce check's **Decode it**).
    DecodeOpen(faraday_kernel::FileId),
    /// Check a signer opens on a fee bump's pair (Sign a transaction's **Compare**): this file of
    /// Files as Sent, the PSBT under review, named, as Returned. Withheld: it carries the PSBT.
    #[withheld]
    SignerPair(
        faraday_kernel::FileId,
        faraday_port::bytes::Bytes,
        faraday_text::Text,
    ),
    /// Sign a message opens begun at this address (Check an address's **Sign a message with this
    /// address**).
    SignAt(faraday_kernel::session::MessageAt),
    /// A key's details' **Sign a message**: the page opens begun with the wallets of that key,
    /// by its fingerprint, the only ones listed (`main`'s `SignMessageKey`).
    SignOfKey([u8; 4]),
}

impl Msg {
    /// Another device's copy, scanned for Spend's Collect: merged into the spend under the
    /// scan's name, by the spend that asked for it.
    #[must_use]
    pub fn spend_scanned(bytes: faraday_port::bytes::Bytes) -> Msg {
        Msg::Spend(faraday_kernel::FlowMsg::Own(faraday_spend::Own::Scanned(
            bytes,
        )))
    }

    /// Another device's copy of the spend under way, handed over where it was read (Home's Scan):
    /// merged into the spend under the scan's name, with no scan of the spend's own asked.
    #[must_use]
    pub fn spend_copy(bytes: faraday_port::bytes::Bytes) -> Msg {
        Msg::Spend(faraday_kernel::FlowMsg::Own(faraday_spend::Own::Collect {
            name: faraday_spend::scanned_name(),
            bytes,
        }))
    }

    /// A held PSBT of the open spend's transaction, pressed in Files: its signatures are merged
    /// into the spend, as Collect's own pick of it does.
    #[must_use]
    pub fn spend_collect(id: faraday_kernel::FileId) -> Msg {
        Msg::Spend(faraday_kernel::FlowMsg::Own(faraday_spend::Own::Press(
            faraday_spend::Press::CollectFile(id),
        )))
    }

    /// The open spend is given up, where Spend from a backup starts over or ends.
    #[must_use]
    pub fn spend_given_up() -> Msg {
        Msg::Spend(faraday_kernel::FlowMsg::Own(faraday_spend::Own::GivenUp))
    }

    /// A held PSBT is given to Spend: the file is read and the flow opens on it.
    #[must_use]
    pub fn spend_file(id: faraday_kernel::FileId) -> Msg {
        Msg::Spend(faraday_kernel::FlowMsg::Own(faraday_spend::Own::File(id)))
    }

    /// As [`Msg::spend_file`], for a PSBT Spend from a backup brings: a spend under way is kept.
    #[must_use]
    pub fn spend_brought(id: faraday_kernel::FileId) -> Msg {
        Msg::Spend(faraday_kernel::FlowMsg::Own(faraday_spend::Own::Brought(
            id,
        )))
    }

    /// As [`Msg::spend_file`], for a PSBT Import and sign brought in from the stick of this identity.
    #[must_use]
    pub fn spend_from(id: faraday_kernel::FileId, stick: faraday_text::Text) -> Msg {
        Msg::Spend(faraday_kernel::FlowMsg::Own(faraday_spend::Own::FileFrom(
            id, stick,
        )))
    }

    /// A held transaction or PSBT is given to Decode: the file is read and the flow opens on its
    /// result.
    #[must_use]
    pub fn decode_file(id: faraday_kernel::FileId) -> Msg {
        Msg::Decode(faraday_decode::Msg::file(id))
    }

    /// Files' **Check** on a signed message's file: Check a signed message reads it.
    #[must_use]
    pub fn check_message_file(id: faraday_kernel::FileId) -> Msg {
        Msg::Messages(faraday_messages::Msg::check_file(id))
    }

    /// Files' **Sign this message** on a text file: Sign a message begins afresh on its words.
    #[must_use]
    pub fn sign_message_file(id: faraday_kernel::FileId) -> Msg {
        Msg::Messages(faraday_messages::Msg::sign_file(id))
    }

    /// Sign a message begins with this text, as a scan read it, as the message.
    #[must_use]
    pub fn sign_message_text(text: faraday_text::secret::SecretText) -> Msg {
        Msg::Messages(faraday_messages::Msg::sign_text(text))
    }

    /// Files' ⋮ **Check a signer**: Check a signer opens afresh with the file as Returned.
    #[must_use]
    pub fn signer_file(id: faraday_kernel::FileId) -> Msg {
        Msg::Decode(faraday_decode::Msg::signer_file(id))
    }
}

impl From<Press> for Msg {
    /// Each child's press goes to that child.
    fn from(press: Press) -> Msg {
        match press {
            Press::Spend(p) => Msg::Spend(p.into()),
            Press::Decode(p) => Msg::Decode(p.into()),
            Press::Signer(p) => Msg::Decode(p.into()),
            Press::Nonce(p) => Msg::Decode(p.into()),
            Press::Messages(p) => Msg::Messages(p.into()),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    /// Opens a page.
    Open(Page),
    /// Leaves the area with the given ending.
    Leave(Ending),
    /// Asks for a scan for the given purpose.
    Scan(ScanFor),
    /// Opens Files, where a file is brought in (Decode's Open Files).
    Files,
    /// **Bring in from** the stick that is in: its visit, from the page shown.
    Visit,
    /// Load a wallet: Decode's Load a wallet, from a transaction taken apart while none is
    /// loaded (`docs/WALLETS.md`).
    LoadWallet,
    /// Open this wallet (Check a signed message found its address in it).
    Wallet(WalletId),
    /// A take-away's Write: these files of the Outbox go to the stick.
    Write(Vec<faraday_text::Text>),
    /// Show this text as a code on the public code sheet.
    Code(CodeOf, faraday_text::Text),
    /// Practice's sample, asked for by a page of the area (Check a signed message's Use a
    /// sample): the online composite's strip loads it.
    Sample(faraday_kernel::SampleAsk),
    /// Check a signer asks for a key by its fingerprint: its seed, checked against the
    /// fingerprint (`seed`), or any form of it (`docs/SIGNER-CHECK.md` §12).
    LoadKey {
        /// The key's master fingerprint.
        fingerprint: [u8; 4],
        /// A key that signed: its seed is asked for, and must make the fingerprint.
        seed: bool,
    },
    /// Spend is short of a key of this loaded wallet: Add a key opens for it on the form of this
    /// code, or the wallet's key scanner where none is given.
    SpendKey {
        /// The spend's wallet.
        wallet: WalletId,
        /// The form to type the key in; none for the camera.
        form: Option<u8>,
    },
    /// Spend is short of a key: the vault of this file, by its name, is unlocked, and the person
    /// comes back to the spend.
    Unlock(faraday_kernel::FileId, faraday_text::Text),
    /// Finish's Lock, asked first.
    LockAsk,
    /// Finish's Lock and write: these files of the Outbox, to the stick in, else to the one of
    /// this identity, which the PSBT came from.
    LockWrite(Vec<faraday_text::Text>, Option<faraday_text::Text>),
    /// Finish's Power off, asked first.
    PowerOff,
    /// Spend is short of a key and no vault file is held: the vaults are shown.
    Vaults,
    /// Spend is short of a key of this wallet: the seeds the open vaults keep with no passphrase.
    VaultSeeds(faraday_kernel::WalletId),
    /// A key of this wallet signs nothing until its backup is done: the wallet's Back up opens.
    BackUp(faraday_kernel::WalletId),
    /// Spend's register sheet ticked these keys of the wallet it registered: the wallets' key
    /// checks take them.
    Ticked {
        /// The wallet registered.
        wallet: WalletId,
        /// The wallet the sheet asked about.
        from: Box<faraday_bip::policy::WalletPolicy>,
        /// One flag per key of `from`: whether the person ticked it.
        ticks: Vec<bool>,
    },
    /// Spend's Review ticked or unticked a key of the loaded wallet: the wallets' key checks
    /// toggle it.
    TickKey {
        /// The wallet the key is of.
        wallet: WalletId,
        /// The key's place among the wallet's keys.
        key: u8,
    },
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the spend page.
    Spend(FlowPress<faraday_spend::Step, faraday_spend::Press>),
    /// A press on the decode page.
    Decode(faraday_decode::Press),
    /// A press on the signer check page.
    Signer(faraday_decode::SignerOf),
    /// A press on the Nonce check page.
    Nonce(faraday_decode::NonceOf),
    /// A press on the messages page.
    Messages(faraday_messages::Press),
}
