use faraday_kernel::{Ending, FlowMsg, Gate, Message, ScanFor, WalletId};
use faraday_port::bytes::Bytes;
use faraday_port::storage::StickId;
use faraday_present::Pressed;
use faraday_text::Text;

use crate::{Kind, Step};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// Another place on the Where card, keeping the first vault in use.
    AddPlace,
    /// Place `p` taken out before its write.
    RemovePlace(usize),
    /// Place `p` taken out after its write, as "I destroyed this copy".
    Destroyed(usize),
    /// Place `p` keeps only vault `v`'s stick.
    PlaceVault(usize, usize),
    /// Place `p` also keeps, or stops keeping, the stick of vault `v`.
    AlsoVault(usize, usize),
    /// **One stick for both** at place `p`.
    Together(usize),
    /// The stick of place `p` carries the key's public files.
    PublicAt(usize),
    /// Vault `v` is an existing one, or a new one.
    VaultExisting(usize),
    /// Continue on the Where card.
    Continue,
    /// The figure of slot `s` pressed: the next stick is for it, or its sheet opens.
    Want(usize),
    /// **Check it later** pressed on slot `s`.
    AskLater(usize),
    /// **Check it later** chosen in its dialog.
    PutOff,
    /// Check it later's dialog closed unanswered: the figure still waits.
    LaterCancel,
    /// A checked stick's sheet closed: **Close**, a press beside it, Back or Escape.
    SheetClose,
    /// **Change the plan** under a card: the Where card opens.
    ChangePlan,
    /// A way in to a flow of this kind (the Secure Boot keys tile): the flow of that kind is
    /// shown, resumed where one is in progress, and its page opens.
    Begin(Kind),
    /// **Use another** on the stick being read.
    UseAnother,
    /// Back up's **Lock and write**: the wallet's checklist, handed over for the lock
    /// (`docs/BACKUP-FLOW.md` §10.2). Boxed: the shape and the answers are large.
    Wallet(Box<crate::Handed>),
    /// Back up begun on a wallet: where this wallet's flow is past its lock, the marks it carried
    /// go back to Back up (`Out::MarksKept`).
    BackUpBegun {
        /// The wallet Back up was begun on.
        wallet: WalletId,
        /// The wallet's descriptor checksum.
        checksum: Text,
    },
    /// A file was deleted from a stick (zeroing's `Deleted`): a slot that wrote it is not
    /// written any more, here and beside.
    Deleted {
        /// The stick's id.
        stick: StickId,
        /// The stick's label.
        label: Text,
        /// The stick's FAT volume serial, if it has one.
        serial: Option<u32>,
        /// The file's name.
        name: Text,
    },
    /// A stick's whole partition was emptied, or may have been (zeroing's `Emptied`): every
    /// slot written to it is not written any more, here and beside.
    Emptied {
        /// The stick's id.
        stick: StickId,
        /// The stick's label.
        label: Text,
        /// The stick's FAT volume serial, if it has one.
        serial: Option<u32>,
    },
    /// What the stick read at Write said of its room.
    Room {
        /// The stick's id.
        stick: Text,
        /// Its free bytes, or why it has none to give.
        room: RoomRead,
    },
    /// A file's bytes taken from the Outbox for its write; `None` where the session no longer
    /// holds it.
    #[withheld]
    Took {
        /// The stick's id.
        stick: Text,
        /// The file's name.
        name: Text,
        /// Its bytes.
        bytes: Option<Bytes>,
    },
    /// The write job's answer: the bytes taken, with their SHA-256.
    #[withheld]
    Hashed {
        /// The stick's id.
        stick: Text,
        /// The file's name.
        name: Text,
        /// Its bytes.
        bytes: Bytes,
        /// Their SHA-256.
        sha: [u8; 32],
    },
    /// The stick's answer to a file's write.
    Wrote {
        /// The stick's id.
        stick: Text,
        /// The file's name, as sent.
        name: Text,
        /// What the stick did.
        how: Wrote,
    },
    /// A file read back off the stick after its write; `None` where it did not read.
    #[withheld]
    ReadBack {
        /// The stick's id.
        stick: Text,
        /// The name it was written as.
        name: Text,
        /// Its bytes.
        bytes: Option<Bytes>,
    },
    /// The read back job's answer: whether the file read back is the one written.
    BackChecked {
        /// The stick's id.
        stick: Text,
        /// The name it was written as.
        name: Text,
        /// It is.
        same: bool,
    },
    /// **Save as {name}** on a vault's name taken by a file nothing proves (F203).
    SaveBeside,
    /// The Sticks and vaults card's Vaults stepper: one more vault, or one fewer.
    Vaults(bool),
    /// The Sticks and vaults card's Sticks stepper: one more stick, or one fewer.
    Sticks(bool),
    /// A vault chip pressed: chosen to place, or let go where it was chosen. The stick it was
    /// pressed on, or none on the list of vaults on no stick.
    Chip(usize, Option<usize>),
    /// The chip chosen goes on stick `p`: put there from the list, or copied there and kept
    /// where it is (`true`), or moved there (`false`).
    PutOn(usize, bool),
    /// Vault `v` taken off stick `p`, back to the list: `(p, v)`.
    TakeOff(usize, usize),
    /// **Use the boot stick** on the waiting figure of slot `s`.
    UseBoot(usize),
    /// The session released a key held for this backup, once every stick was written.
    Released,
}

/// What a stick did with a file's write.
#[derive(faraday_kernel::Public, PartialEq, Eq)]
pub enum Wrote {
    /// Written, under this name.
    As(Text),
    /// Not written: its name is taken by a file nothing proves is the vault's.
    Taken {
        /// The name of the file on the stick.
        on_stick: Text,
        /// That file's SHA-256.
        sha: [u8; 32],
    },
    /// Not written: the stick cannot be written.
    ReadOnly,
    /// Not written.
    Failed,
}

/// What a stick said of its room when it was read at Write.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum RoomRead {
    /// Its free bytes.
    Free(u64),
    /// It is not FAT32.
    NotFat,
    /// It cannot be written.
    ReadOnly,
    /// It could not be read.
    Unreadable,
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// Show the flow's page: a way in began or resumed it, or a lock carried it on screen.
    Open,
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
    /// Lock, and write on the other side of it: the Lock card's one press.
    LockAndWrite,
    /// Vaults no place keeps any more, by salt: the session closes each open one that holds only
    /// this flow's key.
    Dropped(Vec<[u8; 32]>),
    /// The answer to `Own::BackUpBegun`: the wallet's flow is past its lock, and this is what the
    /// person marked done on its checklist before the lock (`docs/BACKUP-FLOW.md` §10.2).
    /// Boxed: the marks are many lists.
    MarksKept {
        /// The wallet Back up was begun on.
        wallet: WalletId,
        /// The marks the flow carried.
        marks: Box<crate::Marked>,
    },
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends: only the controls a card draws.
#[derive(Clone, Debug, PartialEq, Pressed)]
pub enum Press {
    /// **Add a place**.
    AddPlace,
    /// **Remove** on place `p`.
    RemovePlace(usize),
    /// **I destroyed this copy** on place `p`.
    Destroyed(usize),
    /// Vault `v` on place `p`'s row of vaults.
    PlaceVault(usize, usize),
    /// **Also** vault `v` on place `p`.
    AlsoVault(usize, usize),
    /// **One stick for both** on place `p`.
    Together(usize),
    /// **Public files here** on place `p`.
    PublicAt(usize),
    /// **An existing vault** or **A new vault** on vault `v`'s line.
    VaultExisting(usize),
    /// The figure of slot `s`.
    Want(usize),
    /// **Check it later** under the figures, for slot `s`.
    AskLater(usize),
    /// **Check it later** in its dialog.
    PutOff,
    /// **Cancel** in Check it later's dialog, or the dialog closed.
    LaterCancel,
    /// **Close** on a checked stick's sheet, or the sheet closed.
    SheetClose,
    /// **Change the plan** under a card.
    ChangePlan,
    /// **Use another {stick}** on the stick refused at Write.
    UseAnother,
    /// **Save as {name}** on a vault's name taken (F203).
    SaveBeside,
    /// The Vaults stepper's + (`true`) or − (`false`).
    Vaults(bool),
    /// The Sticks stepper's + (`true`) or − (`false`).
    Sticks(bool),
    /// A vault chip: vault `v` on stick `p`, or on the list (`None`).
    Chip(usize, Option<usize>),
    /// **Put on**, **Copy to** (`true`) or **Move to** (`false`) stick `p`.
    PutOn(usize, bool),
    /// **Take off** vault `v` on stick `p`: `(p, v)`.
    TakeOff(usize, usize),
    /// **Use the boot stick** on slot `s`'s figure.
    UseBoot(usize),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::AddPlace => Own::AddPlace,
            Press::RemovePlace(p) => Own::RemovePlace(p),
            Press::Destroyed(p) => Own::Destroyed(p),
            Press::PlaceVault(p, v) => Own::PlaceVault(p, v),
            Press::AlsoVault(p, v) => Own::AlsoVault(p, v),
            Press::Together(p) => Own::Together(p),
            Press::PublicAt(p) => Own::PublicAt(p),
            Press::VaultExisting(v) => Own::VaultExisting(v),
            Press::Want(s) => Own::Want(s),
            Press::AskLater(s) => Own::AskLater(s),
            Press::PutOff => Own::PutOff,
            Press::LaterCancel => Own::LaterCancel,
            Press::SheetClose => Own::SheetClose,
            Press::ChangePlan => Own::ChangePlan,
            Press::UseAnother => Own::UseAnother,
            Press::SaveBeside => Own::SaveBeside,
            Press::Vaults(more) => Own::Vaults(more),
            Press::Sticks(more) => Own::Sticks(more),
            Press::Chip(v, p) => Own::Chip(v, p),
            Press::PutOn(p, copy) => Own::PutOn(p, copy),
            Press::TakeOff(p, v) => Own::TakeOff(p, v),
            Press::UseBoot(s) => Own::UseBoot(s),
        }
    }
}

/// What the flow tells the person once, apart from a refusal.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// A kept backup did not read and was dropped, as `main` said it.
    Dropped,
    /// A copy the flow wrote was deleted, or its stick emptied: its stick is to be written again.
    CopyGone,
    /// Back up's Lock and write, refused: a backup of the wallet is past its lock and not done.
    PastLock,
}
