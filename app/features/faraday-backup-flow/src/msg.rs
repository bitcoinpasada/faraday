use faraday_board::BoardPress;
use faraday_kernel::feature::UnlockAnswer;
use faraday_kernel::session::NoRandomness;
use faraday_kernel::vaults::{CopyStop, FlowCreated, PutEveryRefused, WalletCopied};
use faraday_kernel::{Ending, FileId, FlowMsg, Gate, Message, ScanFor, Ticket, WalletId};
use faraday_keys::vault::VaultId;
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::event::Typed;
use faraday_port::storage::{Codes, StickId};
use faraday_present::Pressed;
use faraday_text::Text;

use crate::{Entry, Kind, Step};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// Place `p` taken out after its write, as "I destroyed this copy".
    Destroyed(usize),
    /// The stick of place `p` carries the key's public files.
    PublicAt(usize),
    /// Vault `v` is an existing one, or a new one.
    VaultExisting(usize),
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
    /// **Continue the backup** or **Back up first** on a key's page: the flow that made the key of
    /// this kind known by these bytes (a GPG fingerprint, a Secure Boot owner GUID) is shown on
    /// its step, and its page opens. Nothing where no flow here made it.
    Resume(Kind, Vec<u8>),
    /// A public key of Files was chosen to restore its key from its paperkey: the file is read.
    Restore(FileId),
    /// The file of the public key chosen, for the ticket that asked: its restore's flow is shown.
    #[withheld]
    RestoreRead(Ticket, Result<Bytes, ()>),
    /// A press or a key on the paperkey's lines at a restore's Make card. Withheld: a key is part
    /// of the secret.
    #[withheld]
    Line(LinePress),
    /// **Scan the paperkey** at a restore's Make card.
    ScanPaperkey,
    /// The camera's answer to it, the code's bytes: the lines paperkey prints, or its raw form.
    /// Withheld: the paperkey is a secret.
    #[withheld]
    PaperkeyScanned(Bytes),
    /// The open vault that already holds the key restored, pressed under why it was refused.
    ShowVault(VaultId),
    /// **Use another** on the stick being read.
    UseAnother,
    /// Vault `v` is tried with this vault file of the inbox or the outbox.
    UseFile(usize, FileId),
    /// **Open {vault}** on vault `v`'s row: its passphrase field opens.
    Open(usize),
    /// A press on the passphrase field.
    Pass(pass::Press),
    /// **Unlock {vault}** on vault `v`'s row: the vault owner unlocks its file with the
    /// passphrase typed.
    Unlock(usize),
    /// **I do not have its passphrase** on vault `v`'s row: the file tried for it is given up.
    NoPassphrase(usize),
    /// **A new vault beside it**: vault `v` of the plan becomes a new one.
    BesideIt(usize),
    /// **Use another stick** for vault `v`: back to Bring in the sticks for its places.
    AnotherStick(usize),
    /// What the round's copy stopped for is typed back from its copy on paper: Add a key opens.
    FromCopy,
    /// The string Add a key was opened for is kept with its key: the copy goes on.
    StringKept,
    /// A key typed in the passphrase field, from the route the runtime sends keys through (04
    /// §12.6.7): the character is the passphrase's, so the variant is withheld from the log.
    #[withheld]
    Key(Typed),
    /// The vault owner's answer to vault `v`'s unlock: the vault opened, or why it stays locked.
    Unlocked(usize, Result<VaultId, UnlockAnswer>),
    /// **Make {vault}** on vault `v`'s row: Make a new vault opens for it.
    Create(usize),
    /// The vault owner's answer to it: the vault made, or none.
    VaultMade(usize, Option<FlowCreated>),
    /// A press on the GPG key's name or email on the Make card: typing goes to it, its caret
    /// where the press placed it (the text field's press), else at its end.
    Entry(Entry, Option<faraday_text_field::Press>),
    /// A key typed in the Make card's name or email, from the field's own route.
    #[withheld]
    EntryKey(Typed),
    /// The GPG key's term chosen on the Make card, in years; 0 is never.
    Term(u32),
    /// The session's answer to the draw for the key the Make card asked (its ticket): the bytes
    /// the key is made from, or why there are none. Withheld: the bytes are the key's.
    #[withheld]
    Drew(Ticket, Result<Bytes, NoRandomness>),
    /// The make job's key, for the Make card's ask (its ticket). Withheld and boxed: the key's
    /// record holds its secret parts.
    #[withheld]
    Made(Ticket, Box<faraday_keys::gpg::Made>),
    /// The vault owner's answer to the key's write into the plan's vaults, all or none (its
    /// ticket): written into every one, or the vault that refused and why.
    Put(Ticket, Result<(), PutEveryRefused>),
    /// The vault owner's answer to a wallet's **Copy the key** (its ticket): what the flow keeps of
    /// the vaults filled, or why none was changed.
    Copied(Ticket, Box<Result<WalletCopied, CopyStop>>),
    /// A wallet file of Files read for that copy (its ticket). Withheld: a file's bytes.
    #[withheld]
    DescriptionRead(Ticket, Result<Bytes, faraday_keys::Refusal>),
    /// The Secure Boot feature's keys for the Make card's ask (its ticket), or why none were
    /// made. Withheld and boxed: the record holds the private keys.
    #[withheld]
    KeysMade(Ticket, Box<Result<crate::MadeKeys, crate::KeysNotMade>>),
    /// The Outbox's answer to a public file made with the keys (its ticket names which).
    PublicPut(
        Ticket,
        Result<faraday_kernel::FileId, faraday_keys::Refusal>,
    ),
    /// Back up's **Lock and write**: the wallet's checklist, handed over for the lock
    /// (`docs/BACKUP-FLOW.md` §10.2). Boxed: the shape and the answers are large.
    Wallet(Box<crate::Handed>),
    /// A wallet's plan changed after its lock on Back up's board: the wallet by its description's
    /// checksum, and the answers as the change leaves them (`docs/BACKUP-FLOW.md` §15.8). Its flow,
    /// this one or one beside it, takes the change or says why not.
    Plan {
        /// The wallet's descriptor checksum.
        checksum: Text,
        /// The plan's answers. Boxed: they are large.
        to: Box<faraday_plan::Answers>,
    },
    /// A press on the board of a wallet's plan card, after its lock.
    Board(Box<BoardPress>),
    /// Back up begun on a wallet: where this wallet's flow is past its lock, the marks it carried
    /// go back to Back up (`Out::MarksKept`).
    BackUpBegun {
        /// The wallet Back up was begun on.
        wallet: WalletId,
        /// The wallet's descriptor checksum.
        checksum: Text,
        /// What tells the wallet in any order of its keys (`faraday_kernel::vaults::wallet_same`).
        same: Text,
    },
    /// The wallet's Public files put this file in the Outbox, made from the plan's answers where the
    /// wallet's flow is past its lock: it is the plan's file of the name from now on.
    PublicMade {
        /// The wallet's descriptor checksum.
        checksum: Text,
        /// The file's name.
        name: Text,
        /// The SHA-256 of its bytes.
        sha: [u8; 32],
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
    /// The flow's page opened, or was come back to.
    Shown,
    /// The memory this computer has free, MiB, asked before a stick's vault files are read.
    MemoryFree {
        /// The stick's id.
        stick: Text,
        /// The MiB free; none where the computer does not say.
        free: Option<u32>,
    },
    /// A vault file read off a stick; `None` where it did not read.
    #[withheld]
    VaultCame {
        /// The stick's id.
        stick: Text,
        /// The file's name.
        name: Text,
        /// Its bytes.
        bytes: Option<Bytes>,
    },
    /// The read job's answer: the file's SHA-256 and its bytes; `None` where it is no vault.
    #[withheld]
    VaultLooked {
        /// The stick's id.
        stick: Text,
        /// The file's name.
        name: Text,
        /// Its SHA-256 and its bytes.
        file: Option<([u8; 32], Bytes)>,
    },
    /// The Inbox's answer to a vault file taken off a stick for a vault of the plan.
    VaultInFiles {
        /// The plan's vault.
        vault: usize,
        /// The file is tried beside the vault's proved copy.
        tries: bool,
        /// The name it has in Files; `None` where it was not taken.
        name: Option<Text>,
    },
    /// The stick's file of this name is vault `v`.
    PickFile(usize, Text),
    /// **A new vault beside them** for vault `v`.
    PickBeside(usize),
    /// Which copy of a vault to unlock: the stick's, or the one in Files.
    UseCopy(bool),
    /// **Use {file} for {vault}** on the card of the stick read.
    UseBeside(usize, Text),
    /// What the stick read said of its room.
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
    /// A picture read back off the stick after its write, with what its codes hold; `None` where it did
    /// not read.
    #[withheld]
    CodesBack {
        /// The stick's id.
        stick: Text,
        /// The name it was written as.
        name: Text,
        /// Its bytes and its codes.
        read: Option<Codes>,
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
    /// A press on the sheet that asks what the seeds' records keep, before a wallet's copy.
    Keep(KeepPress),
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
    /// The session released a key held for this backup, once every stick was written, or moved a
    /// file the backup wrote to Files, once it is done.
    Released,
    /// The vault owner saw to the vaults taken out of the plan after the key was made.
    LetGo,
}

/// A press on the sheet that asks, before a wallet's **Copy the key**, what the record of a seed
/// with a codex32 set or a BIP-85 origin keeps.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum KeepPress {
    /// Seed `.0` of the sheet's field `.1` kept or left out.
    Tick(usize, usize),
    /// **Save**: the copy goes on, the choices standing for the rest of this backup's start.
    Save,
    /// **Cancel**, or the sheet closed: nothing is copied.
    Cancel,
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
        /// That file's SHA-256; none where it could not be read.
        sha: Option<[u8; 32]>,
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

/// What is done to the paperkey's lines at a restore's Make card.
#[derive(PartialEq)]
pub enum LinePress {
    /// The line's box pressed; its caret goes where the press placed it.
    At(Option<faraday_text_field::Press>),
    /// A key typed in it.
    Key(Typed),
    /// **Next line**: the line typed so far ends.
    Next,
    /// **Type line n again**: line `n` and those after it are cleared.
    Again(u32),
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
    /// The public key chosen to restore from is not one Faraday restores (a scanned one, filed):
    /// the sheet of public keys lists it with why.
    PublicKeys,
    /// A press that would show a secret.
    Reveal(Gate),
    /// Lock, and write on the other side of it: the Lock card's one press.
    LockAndWrite,
    /// Add a key opens to type back what the round's copy lacks, on this key form's code where one
    /// is told (`faraday_forms::Form::code`).
    AddKey(Option<u8>),
    /// Add a key opens for the one codex32 string the round's copy lacks, whose key is loaded; it
    /// comes back as [`Own::StringKept`].
    TypeString(faraday_kernel::session::WantedString),
    /// Show the open vault of this file of Files, by the name it shows.
    ShowVault(FileId, Text),
    /// The Make card needs the time checked this power-on: Set the time is shown.
    SetTime,
    /// The Make card asks the Secure Boot feature for an owner's keys: `by` is the ask, which
    /// the answer (`Own::KeysMade`) carries back; the owner is as typed.
    MakeSecureBoot {
        /// The Make card's ask.
        by: Ticket,
        /// The owner as typed.
        owner: Text,
    },
    /// The plan of a wallet's backup past its lock, as its flow keeps it: after `MarksKept`, and
    /// after each change of it, so that Back up's board shows and changes that plan and no older one.
    PlanNow(Box<crate::PlanNow>),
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
    /// **I destroyed this copy** on place `p`.
    Destroyed(usize),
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
    /// A vault file of the stick read, pressed as vault `v`.
    PickFile(usize, Text),
    /// **A new vault beside them** for vault `v`.
    PickBeside(usize),
    /// **Use {label}'s copy**: the stick's, or the one in Files.
    UseCopy(bool),
    /// **Use {file} for {vault}** on the card of the stick read.
    UseBeside(usize, Text),
    /// **Cancel** in Check it later's dialog, or the dialog closed.
    LaterCancel,
    /// A press on the sheet that asks what the seeds' records keep.
    Keep(KeepPress),
    /// **Close** on a checked stick's sheet, or the sheet closed.
    SheetClose,
    /// A press on the board of a wallet's plan card.
    Board(Box<BoardPress>),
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
    /// **Use {file} for {vault}** on vault `v`'s row.
    UseFile(usize, FileId),
    /// **Open {vault}** on vault `v`'s row.
    Open(usize),
    /// **Make {vault}** on vault `v`'s row.
    Create(usize),
    /// A press on the passphrase field.
    Pass(pass::Press),
    /// **Unlock {vault}** on vault `v`'s row.
    Unlock(usize),
    /// **I do not have its passphrase** on vault `v`'s row.
    NoPassphrase(usize),
    /// **A new vault beside it** under vault `v`'s I do not have its passphrase.
    BesideIt(usize),
    /// **Use another stick** there.
    AnotherStick(usize),
    /// **Add the key from its copy**, or **Type share D from its copy**.
    FromCopy,
    /// A key typed in the passphrase field, by the field's own route.
    PassKey(Typed),
    /// The GPG key's name or email on the Make card.
    Entry(Entry),
    /// A press on the Make card's name or email placing its caret, by the text field's press.
    EntryAt(Entry, faraday_text_field::Press),
    /// A key typed in the Make card's name or email, by the field's own route.
    EntryKey(Typed),
    /// A term on the Make card, in years; 0 is **Never**.
    Term(u32),
    /// The box of the paperkey's line being typed.
    Line,
    /// A press on that line placing its caret.
    LineAt(faraday_text_field::Press),
    /// A key typed in that line, by the field's own route.
    LineKey(Typed),
    /// **Next line**.
    NextLine,
    /// **Type line n again**.
    LineAgain(u32),
    /// **Scan the paperkey**.
    ScanPaperkey,
    /// The open vault that already holds the key, by its name.
    ShowVault(VaultId),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Destroyed(p) => Own::Destroyed(p),
            Press::PublicAt(p) => Own::PublicAt(p),
            Press::VaultExisting(v) => Own::VaultExisting(v),
            Press::Want(s) => Own::Want(s),
            Press::AskLater(s) => Own::AskLater(s),
            Press::PutOff => Own::PutOff,
            Press::PickFile(v, name) => Own::PickFile(v, name),
            Press::PickBeside(v) => Own::PickBeside(v),
            Press::UseCopy(stick) => Own::UseCopy(stick),
            Press::UseBeside(v, name) => Own::UseBeside(v, name),
            Press::LaterCancel => Own::LaterCancel,
            Press::Keep(p) => Own::Keep(p),
            Press::SheetClose => Own::SheetClose,
            Press::Board(p) => Own::Board(p),
            Press::ChangePlan => Own::ChangePlan,
            Press::UseAnother => Own::UseAnother,
            Press::SaveBeside => Own::SaveBeside,
            Press::Vaults(more) => Own::Vaults(more),
            Press::Sticks(more) => Own::Sticks(more),
            Press::Chip(v, p) => Own::Chip(v, p),
            Press::PutOn(p, copy) => Own::PutOn(p, copy),
            Press::TakeOff(p, v) => Own::TakeOff(p, v),
            Press::UseBoot(s) => Own::UseBoot(s),
            Press::UseFile(v, file) => Own::UseFile(v, file),
            Press::Open(v) => Own::Open(v),
            Press::Create(v) => Own::Create(v),
            Press::Pass(p) => Own::Pass(p),
            Press::Unlock(v) => Own::Unlock(v),
            Press::NoPassphrase(v) => Own::NoPassphrase(v),
            Press::BesideIt(v) => Own::BesideIt(v),
            Press::AnotherStick(v) => Own::AnotherStick(v),
            Press::FromCopy => Own::FromCopy,
            Press::PassKey(t) => Own::Key(t),
            Press::Entry(e) => Own::Entry(e, None),
            Press::EntryAt(e, p) => Own::Entry(e, Some(p)),
            Press::EntryKey(t) => Own::EntryKey(t),
            Press::Term(y) => Own::Term(y),
            Press::Line => Own::Line(LinePress::At(None)),
            Press::LineAt(p) => Own::Line(LinePress::At(Some(p))),
            Press::LineKey(t) => Own::Line(LinePress::Key(t)),
            Press::NextLine => Own::Line(LinePress::Next),
            Press::LineAgain(n) => Own::Line(LinePress::Again(n)),
            Press::ScanPaperkey => Own::ScanPaperkey,
            Press::ShowVault(id) => Own::ShowVault(id),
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
    /// A change of the wallet's plan after the lock, refused.
    Stays(crate::Stays),
    /// A GPG key was made and its certificate waits in the Outbox for this medium.
    Certificate(faraday_port::values::Medium),
}
