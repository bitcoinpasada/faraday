use faraday_kernel::session::{NoRandomness, OpenFailure, PlacedPair, SealFailure};
use faraday_kernel::{Ending, FlowMsg, Gate, Message, ScanFor, Ticket, WalletId};
use faraday_pass_field::{Msg as PassMsg, Press as PassPress};
use faraday_plan::Item;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, Typed};
use faraday_present::Pressed;
use faraday_present::kef_options::{OptionField, OptionPress};
use faraday_text::secret::SecretText;

use crate::board::BoardPress;
use crate::{Mark, Page, Step};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// Whether `msg`, pressed with a stick in, waits under the Pull sheet until it is out (F357 point
/// 2, "one way to ask for the stick out"): every **Scan my copy** (the Krux code's, the codex32
/// strings' and the SeedQR's), as `main`'s every camera scan did, and the Krux code item's
/// Continue, which makes or checks a code under a passphrase.
#[must_use]
pub fn waits_for_the_stick(state: &crate::State, msg: &Msg) -> bool {
    match msg {
        FlowMsg::Own(Own::Kef(KefMsg::Scan) | Own::ScanCopy | Own::CopyScan) => true,
        FlowMsg::Forward | FlowMsg::ForwardAgain => state.inner().kef_needs_no_stick(),
        _ => false,
    }
}

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// Begin Back up of a wallet (03 §6.1).
    Begin {
        /// The wallet to back up.
        wallet: WalletId,
        /// Where the flow was begun from.
        from: From,
    },
    /// Back up this key: begin Back up of `wallet`, or open the one under way on it, on the first
    /// item of the key's seed that is not done.
    BeginKey {
        /// The wallet that backs the key up.
        wallet: WalletId,
        /// The key.
        key: faraday_bip::keys::Fingerprint,
    },
    /// Finish the backup: open the backup under way on `wallet` as it stands, or begin one.
    Finish {
        /// The wallet a key of which waits for its backup.
        wallet: WalletId,
    },
    /// The plan is made into the checklist.
    Checklist,
    /// Change the plan: back to its questions from the checklist.
    ChangePlan,
    /// Open the row of this item, by what it is: a press from a frame drawn before the rows
    /// changed opens no other item.
    Open(Item),
    /// This item is done: on to the next.
    Next(Item),
    /// Seed `seed` is to be split into Seed XOR parts, again where its key has a set (**Make new
    /// parts**): refused here, before anything is drawn, for a key not on the English list and
    /// where the plan cannot keep the set the key has.
    MakeParts {
        /// The seed's place in the plan.
        seed: usize,
        /// How many parts.
        parts: u8,
    },
    /// The draw the split asked for: the new parts' randomness, so withheld.
    #[withheld]
    PartsDrawn {
        /// The ask's ticket.
        ticket: Ticket,
        /// What came.
        got: Result<Bytes, NoRandomness>,
    },
    /// **Put them away**: the parts on show go, once each is checked or at a second press.
    PartsAway,
    /// **Check my copy of part n** of the open item's seed: the typed check opens for it.
    PartCheck(usize),
    /// **Add randomness**, on the row above the split's buttons.
    AddRandomness,
    /// The descriptor was shown to the watch-only software.
    Shown,
    /// Public files put the files of the checklist's item `item` for a wallet in the Outbox under
    /// these names: the item is done once each is there.
    FilesListed {
        /// The wallet.
        wallet: WalletId,
        /// The checklist's item: the sheets or the public files.
        item: Item,
        /// The files' names.
        names: Vec<faraday_text::Text>,
    },
    /// The Show the descriptor item's row pressed: the wallet's code is shown, and the item done.
    ShowDescriptor,
    /// Seed `seed`'s copy by hand matched in every form (its words typed back, its SeedQR scanned).
    Copied {
        /// The seed's place in the plan.
        seed: usize,
    },
    /// Seed `seed`'s passphrase on paper matched.
    Phrased {
        /// The seed's place in the plan.
        seed: usize,
    },
    /// The vault owner's answer to the plan Make the checklist put in the open vaults.
    PlanSaved(Result<(), faraday_kernel::vaults::PlanRefusal>),
    /// Add a passphrase, under the plan's passphrase line.
    AddPassphrase,
    /// The vault owner's answer to a vault item's Save into.
    VaultSaved(faraday_kernel::vaults::BackupSaved),
    /// The vaults' answer to Lock and write.
    LockAnswered(Result<(), faraday_kernel::vaults::LockRefused>),
    /// The Outbox's answer to files Lock and write made for a stick, by the ask: which they are, or
    /// that they were refused.
    StickFilesPut(
        faraday_kernel::Ticket,
        Result<Vec<faraday_kernel::FileId>, ()>,
    ),
    /// The same of a Krux code's picture and file, with the names they were given there.
    StickPairPut(
        faraday_kernel::Ticket,
        Result<faraday_kernel::session::PlacedPair, ()>,
    ),
    /// A file put for a Lock and write that was stopped left the Outbox.
    StickFileGone,
    /// A press on the sheet that asks what the seeds' records keep before Save into.
    Keep(KeepPress),
    /// A press on **Save without encryption?**.
    Plain(crate::PlainPress),
    /// The answer to the question whether to replace the strings a vault holds under the names of
    /// the plan's.
    Replace(bool),
    /// The vault owner's answer to dating a copy matched in the plan's notes.
    Dated(Result<(), faraday_kernel::vaults::PlanRefusal>),
    /// The session's answer to the strings given it to keep with their key.
    StringsKept(faraday_kernel::session::StringsKept),
    /// A press on the board.
    Board(BoardPress),
    /// The wallet's flow is past its lock, or no longer: paper and files stay as made.
    PastLock(bool),
    /// The wallet's backup flow is past its lock: what was marked done before its Lock and write,
    /// as the flow carried it, stays done, and paper and files stay as made
    /// (`docs/BACKUP-FLOW.md` §10.2, §15.8). Boxed: the marks are many lists.
    MarksKept {
        /// The wallet Back up was begun on.
        wallet: WalletId,
        /// The marks the flow carried.
        marks: Box<crate::Returned>,
    },
    /// The plan of the wallet's backup past its lock, as its flow keeps it: begun on that wallet,
    /// Back up's board shows and changes that plan (`docs/BACKUP-FLOW.md` §15.8). Boxed: it is large.
    PlanNow(Box<crate::PlanNow>),
    /// The session's answer to the set just made of seed `seed`: recorded, its parts, by their
    /// master fingerprints in order, are the seed's set now, and its old set is kept where the
    /// plan can keep it. Refused, the plan stays as it was and no part is shown.
    PartsMade {
        /// The seed's place in the plan.
        seed: usize,
        /// Each part's four-byte checksum.
        parts: Vec<[u8; 4]>,
        /// Whether the key took the set.
        kept: Result<(), faraday_kernel::session::RecordRefusal>,
    },
    /// Seed `seed`'s codex32 strings were made here, each with its share index (a bech32
    /// value): the item compares what is typed back with them, and a scan counts only when it
    /// equals one.
    #[withheld]
    StringsMade {
        /// The seed's place in the plan.
        seed: usize,
        /// Each string with its share index.
        strings: Vec<(usize, SecretText)>,
    },
    /// **I destroyed it** on a kept old Seed XOR part or SLIP-39 share: it leaves the plan.
    OldDestroyed(crate::Old),
    /// **Still kept** on a kept old Seed XOR part or SLIP-39 share: it stays, marked.
    OldKept(crate::Old),
    /// Place `place`'s name is to be typed (a press on the name while a vault is open).
    Rename(usize),
    /// A message of the open place name's field: a key, a press on its box.
    #[withheld]
    NameField(faraday_text_field::Msg),
    /// String `j` of the open codex32 item is to be typed back.
    OpenString(usize),
    /// A key of the codex32 keyboard on the open string, a set action's string or the new
    /// identifier.
    #[withheld]
    StringKey(Key),
    /// A press on the field the open string, a set action's string or the new identifier is typed
    /// into, which a hardware key then types into.
    StringField,
    /// What the camera read off the Codex32QR drawn of the open string.
    #[withheld]
    StringScanned(SecretText),
    /// **Continue** on the open string.
    StringNext,
    /// **Skip** on the open string: a first press asks, a second goes on.
    StringSkip,
    /// Back to the codex32 item's list of strings.
    StringList,
    /// **Add a share** to the set.
    SetAdd,
    /// **Replace** the string at this index.
    SetReplace(usize),
    /// **Rotate the set**.
    SetRotate,
    /// Old string `j` of a rotation is marked.
    SetMark {
        /// The old string's index.
        j: usize,
        /// The mark it was given.
        mark: Mark,
    },
    /// The old strings are marked: count them.
    SetCounted,
    /// Old string `j` is destroyed.
    SetDestroyed(usize),
    /// Leave the set action.
    SetLeave,
    /// Show the string made here at this index, once the device check answers the press's own
    /// ask; on show, hide it.
    ShowString(usize),
    /// Scan the drawn copy of the open string.
    ScanCopy,
    /// The new set's threshold, one more or one fewer.
    SetK(i8),
    /// The new set's strings, one more or one fewer.
    SetN(i8),
    /// **Make share E** or **Make the new set**.
    SetMake,
    /// The draw Make the new set asked for: the new set's randomness, so withheld.
    #[withheld]
    SetDrawn {
        /// The ask's ticket.
        ticket: Ticket,
        /// What came.
        got: Result<Bytes, NoRandomness>,
    },
    /// **Codex32 string** · **Codex32QR**: the string shown as a code to copy by hand, or back.
    Qr,
    /// A block (or, marked by rows, a row) of the Codex32QR marked.
    BlockAt(usize),
    /// The Codex32QR marked row by row (`true`) or block by block.
    Rows(bool),
    /// The open Krux code item's: a press, a typed key or a job's answer. Withheld: a key typed
    /// in its passphrase is a secret.
    #[withheld]
    Kef(KefMsg),
    /// Show (or Hide) the open copy item's seed or passphrase: shown only once the device check
    /// answers the reveal part's ask (`Revealed`).
    CopyShow,
    /// Show (or Hide) the open copy item's SeedQR, as `CopyShow`.
    CopySeedQr,
    /// The device check's answer to the reveal parts (the copy items' and the codex32 items'),
    /// as the composite routes it.
    Revealed(faraday_kernel::reveal::Answer),
    /// What the camera read off a drawn SeedQR whose code is no text (a Compact SeedQR's
    /// entropy): the seed's own bytes, so withheld.
    #[withheld]
    CodeScanned(Bytes),
    /// A key typed into the open copy item's check: a word's letter, so withheld.
    #[withheld]
    CopyKey(Key),
    /// A candidate of the check's word grid picked: a word of the seed, so withheld.
    #[withheld]
    CopyPick(u8),
    /// A press on a cell of the check's word grid, which places the caret: withheld.
    #[withheld]
    CopyAt(usize),
    /// A press on the check's word grid as a field, which a hardware key then types into.
    CopyField,
    /// A press on the passphrase field of a passphrase's check.
    CopyPass(PassPress),
    /// Clear: what is typed into the check is wiped.
    CopyClear,
    /// The SeedQR beside the words, Compact (`true`) or Standard.
    CopyCompact(bool),
    /// A block (or row) of the SeedQR grid marked.
    CopyBlock(usize),
    /// The SeedQR grid marked by rows (`true`) or by blocks.
    CopyRows(bool),
    /// **Scan my copy**: the camera reads the drawn SeedQR.
    CopyScan,
    /// **Keep the words only**: the seed's SeedQR copies become its words.
    CopyKeepWords,
    /// **Which copy was this?** answered: the copy checked is the one at place `p`.
    CopyWhich(usize),
    /// A press on the quick paper backup's own controls (`docs/BACKUP-FLOW.md` §19.2).
    Quick(QuickPress),
}

/// The quick paper backup's own controls (`docs/BACKUP-FLOW.md` §19.2): its screens' buttons
/// beside the seed, its row and its end card's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickPress {
    /// **Make a backup plan**, and the end card's **Change the plan**: the board opens on the
    /// plan as it stands, and the wallet's backup is the board's from then on.
    Plan,
    /// **Krux code**: the seed's paper Krux code joins the plan at its one place, and its card
    /// follows Check my copy.
    Kef,
    /// **Show the SeedQR**: the seed's SeedQR joins the plan beside its words, and shows.
    SeedQr,
    /// **Blank template**: its sheet opens.
    Template,
    /// The Blank template sheet's **Close**.
    Close,
    /// The end card's first receive address: its code.
    Receive,
    /// The end card's **Show wallet QR**: the wallet's code.
    WalletQr,
    /// The end card's **Lock**: it asks first, as the bar's does.
    Lock,
    /// The end card's **Power off**, **Quit** in the online app: the Power sheet.
    PowerOff,
}

/// What the open Krux code item takes (`crate::kef`).
pub enum KefMsg {
    /// The passphrase the code is made under, typed twice.
    Pass(PassMsg),
    /// The passphrase typed once more for Check my code.
    CheckPass(PassMsg),
    /// **Check my code**: the passphrase is asked once more.
    Check,
    /// Cancel or Skip in Check my code: the field is wiped.
    Skip,
    /// **Copy by hand**, or **Show the code**.
    Copy,
    /// A block or a row of the squares to copy by hand.
    Mark(usize),
    /// Blocks or Rows.
    Rows(bool),
    /// **Scan my copy**.
    Scan,
    /// Practice's sample on that scan: the code made here counts as the copy read.
    OwnCode,
    /// **Not on Paper**.
    NotOnPaper,
    /// **Make another**.
    Another,
    /// **Options**: their sheet opens (`true`) or closes.
    Options(bool),
    /// A press on the options.
    Option(OptionPress),
    /// A key typed in the Rounds or Label field.
    OptionKey(OptionField, faraday_port::event::Typed),
    /// The draw for the IV and the count's change answered.
    Drawn {
        /// The ask's ticket.
        ticket: Ticket,
        /// What came.
        got: Result<Bytes, NoRandomness>,
    },
    /// The seal answered: the code's bytes.
    Sealed {
        /// The ask's ticket.
        ticket: Ticket,
        /// What came.
        got: Result<Vec<u8>, SealFailure>,
    },
    /// The Outbox answered the pair.
    Saved {
        /// The ask's ticket.
        ticket: Ticket,
        /// What came.
        got: Result<PlacedPair, faraday_keys::Refusal>,
    },
    /// Check my code's open answered: whether the code holds the seed's words.
    Compared {
        /// The ask's ticket.
        ticket: Ticket,
        /// What came.
        got: Result<bool, OpenFailure>,
    },
    /// The drawn copy, scanned.
    Scanned(SecretText),
    /// A job stopped as the page was left.
    Ended,
}

/// Where a backup was begun from (03 §6.1).
#[derive(Message)]
pub enum From {
    /// The wallet done card of Make a new wallet.
    Create,
    /// A wallet's page or the Backups list: Back goes to the wallet.
    Wallet,
    /// A vault's contents: Back goes to the vault.
    Vault,
    /// Restore's **Back up this wallet**: Back goes to the wallet, and a wallet that takes it
    /// opens on the quick paper backup (`docs/BACKUP-FLOW.md` §19.8).
    Restore,
    /// **Back up this key** in a key's details: the key whose seed's first item not done opens,
    /// and a wallet that takes it opens on the quick paper backup.
    Key(faraday_bip::keys::Fingerprint),
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// The flow ended.
    Leave(Ending),
    /// The checklist finished, and the backup was begun from here.
    Finished(From),
    /// The quick paper backup's checklist is complete, at Check my copy's match or its Krux
    /// code's check (`docs/BACKUP-FLOW.md` §19.7): the backup is done though its end card still
    /// stands, so a creation it was begun from ends now and the idle lock comes back. Told once.
    Complete(From),
    /// The plan keeps this key only on paper and every item but Write to sticks is done: the
    /// session releases it, unless a wallet's backup keeps it until its last stick is written.
    OnPaper(faraday_kernel::KeyId),
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
    /// Add a passphrase to this key: Create opens on its Keys card with the key in its slot and
    /// the passphrase's fields open.
    AddPassphrase(faraday_bip::keys::Fingerprint),
    /// The quick paper backup's end card asks the lock.
    LockAsk,
    /// The quick paper backup's end card asks for the Power sheet.
    PowerOff,
    /// Open Add randomness, from the row above the split's buttons.
    AddRandomness,
    /// Show a public value as a code: the wallet's descriptor, on its code sheet.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// The sheets' or the public files' **Make it** and **Make them**: Public files makes the
    /// item's files for the wallet as the plan's answers stand and puts them in the Outbox.
    MakeFiles {
        /// The wallet.
        wallet: WalletId,
        /// The checklist's item: the sheets or the public files.
        item: Item,
        /// The plan splits the wallet's sheet between its signers.
        split: bool,
        /// The watch-only software, by `faraday_plan::software` row.
        software: [bool; 5],
        /// The public files' form, by `faraday_plan::form` row: the QR picture, the text file.
        form: [bool; 2],
        /// How many keys a split sheet leaves off.
        omit: usize,
    },
    /// The seeds' files' **Make**: a seed's words file (and its SeedQR picture, where the plan
    /// copies it as one) for the Secret out sheet, which asks where it goes.
    Secret(Box<faraday_kernel::SecretOut>),
    /// Write to sticks' **Lock and write**: the checklist, for the wallet's backup flow, which
    /// asks the lock (boxed: the shape and the answers are large).
    LockAndWrite(Box<crate::Handover>),
    /// The plan changed on Back up's board, or on a card, while the wallet's backup is past its
    /// lock: the change is the flow's to take, and its answer is `Own::PlanNow`.
    PlanChanged {
        /// The wallet's descriptor checksum.
        checksum: faraday_text::Text,
        /// The plan's answers as the change leaves them. Boxed: they are large.
        to: Box<faraday_plan::Answers>,
    },
    /// Back up was begun on a wallet: the wallet's backup flow answers with the marks it carried
    /// where it is past its lock (`Own::MarksKept`).
    Begun {
        /// The wallet.
        wallet: WalletId,
        /// The wallet's descriptor checksum, which the flow knows the wallet by.
        checksum: faraday_text::Text,
        /// What tells the wallet in any order of its keys (`faraday_kernel::vaults::wallet_same`).
        same: faraday_text::Text,
    },
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// A press on the sheet that asks, before a vault item's Save into, what the record of a seed with
/// a codex32 set or a BIP-85 origin keeps.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum KeepPress {
    /// Seed `.0` of the sheet's field `.1` kept or left out.
    Tick(usize, usize),
    /// **Save**: the save goes on, with the choices standing for the rest of this backup.
    Save,
    /// **Cancel**, or the sheet closed: nothing is saved.
    Cancel,
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the sheet that asks what the seeds' records keep.
    Keep(KeepPress),
    /// A press on **Save without encryption?**.
    Plain(crate::PlainPress),
    /// The answer to the question whether to replace the strings a vault holds.
    Replace(bool),
    /// Change the plan.
    ChangePlan,
    /// Add a passphrase to the single key: Create opens on its slot.
    AddPassphrase,
    /// Open the row of this item.
    Open(Item),
    /// A press on the board (boxed: the largest press would otherwise size every page's model).
    Board(Box<BoardPress>),
    /// I destroyed it, on a kept old part or share.
    OldDestroyed(crate::Old),
    /// Still kept, on a kept old part or share.
    OldKept(crate::Old),
    /// Split this seed into this many Seed XOR parts.
    MakeParts(usize, u8),
    /// Put the parts on show away.
    PartsAway,
    /// Check my copy of a part, by its place in the set.
    PartCheck(usize),
    /// Add randomness, above the split's buttons.
    AddRandomness,
    /// Place `p`'s name is to be typed.
    Rename(usize),
    /// A press on the open name's box.
    NameBox(faraday_text_field::Press),
    /// A key typed while a name is open.
    NameKey(Typed),
    /// String `j` of the codex32 item is to be typed back.
    OpenString(usize),
    /// A key typed into the open string's field, a set action's string's or the new
    /// identifier's, from the route the runtime sends keys through (04 §12.6.7).
    StringKey(Typed),
    /// A press on that field.
    StringField,
    /// Continue on the open string.
    StringNext,
    /// Skip the open string.
    StringSkip,
    /// Back to the list of strings.
    StringList,
    /// Add a share to the set.
    SetAdd,
    /// Replace the string at this index.
    SetReplace(usize),
    /// Rotate the set.
    SetRotate,
    /// Mark old string `j` of a rotation.
    SetMark(usize, Mark),
    /// Count the marks.
    SetCounted,
    /// Old string `j` is destroyed.
    SetDestroyed(usize),
    /// Leave the set action.
    SetLeave,
    /// Show the string made here at this index, or hide it while it shows.
    ShowString(usize),
    /// Scan the drawn copy of the open string.
    ScanCopy,
    /// The new set's threshold, one more or one fewer.
    SetK(i8),
    /// The new set's strings, one more or one fewer.
    SetN(i8),
    /// **Make share E** or **Make the new set**.
    SetMake,
    /// The string shown as a code to copy by hand, or back.
    Qr,
    /// A block (or row) of the Codex32QR marked.
    BlockAt(usize),
    /// The Codex32QR marked by rows or blocks.
    Rows(bool),
    /// The Krux code's passphrase, typed twice: a press on its field.
    KefPass(PassPress),
    /// A key typed in it, from the route the runtime sends keys through (04 §12.6.7).
    KefKey(Typed),
    /// Check my code's passphrase: a press on its field.
    KefCheckPass(PassPress),
    /// A key typed in it.
    KefCheckKey(Typed),
    /// **Check my code**.
    KefCheck,
    /// Cancel or Skip in Check my code.
    KefSkip,
    /// **Copy by hand**, or **Show the code**.
    KefCopy,
    /// A block or a row of the code's squares.
    KefMark(usize),
    /// Blocks or Rows.
    KefRows(bool),
    /// **Scan my copy**.
    KefScan,
    /// **Not on Paper**.
    KefNotOnPaper,
    /// **Make another**.
    KefAnother,
    /// **Options**, and their sheet's **Close**.
    KefOptions(bool),
    /// A press on the Krux code's options.
    KefOption(OptionPress),
    /// A key typed in the options' Rounds field.
    KefRoundsKey(faraday_port::event::Typed),
    /// A key typed in the options' Label field.
    KefLabelKey(faraday_port::event::Typed),
    /// Show the seed (or the passphrase), and Hide.
    CopyShow,
    /// Show the SeedQR, and Hide.
    CopySeedQr,
    /// A key typed on the check's word grid or into its passphrase field.
    CopyKey(Typed),
    /// A candidate of the check's word grid.
    CopyPick(u8),
    /// A cell of the check's word grid.
    CopyAt(usize),
    /// The check's word grid as the field typing goes to.
    CopyField,
    /// A press on the check's passphrase field.
    CopyPass(PassPress),
    /// Clear.
    CopyClear,
    /// Standard or Compact SeedQR.
    CopyCompact(bool),
    /// A block (or row) of the SeedQR grid.
    CopyBlock(usize),
    /// Rows or blocks.
    CopyRows(bool),
    /// Scan my copy.
    CopyScan,
    /// Keep the words only.
    CopyKeepWords,
    /// Which copy was this: place `p`'s.
    CopyWhich(usize),
    /// Show the descriptor's row: the wallet's code.
    ShowDescriptor,
    /// One of the quick paper backup's own controls.
    Quick(QuickPress),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::ChangePlan => Own::ChangePlan,
            Press::AddPassphrase => Own::AddPassphrase,
            Press::Keep(k) => Own::Keep(k),
            Press::Plain(p) => Own::Plain(p),
            Press::Replace(yes) => Own::Replace(yes),
            Press::Open(n) => Own::Open(n),
            Press::Board(p) => Own::Board(*p),
            Press::OldDestroyed(o) => Own::OldDestroyed(o),
            Press::OldKept(o) => Own::OldKept(o),
            Press::MakeParts(seed, parts) => Own::MakeParts { seed, parts },
            Press::PartsAway => Own::PartsAway,
            Press::PartCheck(j) => Own::PartCheck(j),
            Press::AddRandomness => Own::AddRandomness,
            Press::Rename(p) => Own::Rename(p),
            Press::NameBox(p) => Own::NameField(faraday_text_field::Msg::from(p)),
            Press::NameKey(t) => Own::NameField(faraday_text_field::Msg::Key(t.key)),
            Press::OpenString(j) => Own::OpenString(j),
            // A typed key can be a secret: it becomes the withheld message.
            Press::StringKey(t) => Own::StringKey(t.key),
            Press::StringField => Own::StringField,
            Press::StringNext => Own::StringNext,
            Press::StringSkip => Own::StringSkip,
            Press::StringList => Own::StringList,
            Press::SetAdd => Own::SetAdd,
            Press::SetReplace(j) => Own::SetReplace(j),
            Press::SetRotate => Own::SetRotate,
            Press::SetMark(j, mark) => Own::SetMark { j, mark },
            Press::SetCounted => Own::SetCounted,
            Press::SetDestroyed(j) => Own::SetDestroyed(j),
            Press::SetLeave => Own::SetLeave,
            Press::ShowString(j) => Own::ShowString(j),
            Press::ScanCopy => Own::ScanCopy,
            Press::SetK(d) => Own::SetK(d),
            Press::SetN(d) => Own::SetN(d),
            Press::SetMake => Own::SetMake,
            Press::Qr => Own::Qr,
            Press::BlockAt(b) => Own::BlockAt(b),
            Press::Rows(r) => Own::Rows(r),
            Press::KefPass(p) => Own::Kef(KefMsg::Pass(PassMsg::Press(p))),
            // A typed key can be a secret: it becomes the part's withheld message.
            Press::KefKey(t) => Own::Kef(KefMsg::Pass(PassMsg::Key(t.key, t.by.into()))),
            Press::KefCheckPass(p) => Own::Kef(KefMsg::CheckPass(PassMsg::Press(p))),
            Press::KefCheckKey(t) => Own::Kef(KefMsg::CheckPass(PassMsg::Key(t.key, t.by.into()))),
            Press::KefCheck => Own::Kef(KefMsg::Check),
            Press::KefSkip => Own::Kef(KefMsg::Skip),
            Press::KefCopy => Own::Kef(KefMsg::Copy),
            Press::KefMark(b) => Own::Kef(KefMsg::Mark(b)),
            Press::KefRows(r) => Own::Kef(KefMsg::Rows(r)),
            Press::KefScan => Own::Kef(KefMsg::Scan),
            Press::KefNotOnPaper => Own::Kef(KefMsg::NotOnPaper),
            Press::KefAnother => Own::Kef(KefMsg::Another),
            Press::KefOptions(on) => Own::Kef(KefMsg::Options(on)),
            Press::KefOption(p) => Own::Kef(KefMsg::Option(p)),
            Press::KefRoundsKey(t) => Own::Kef(KefMsg::OptionKey(OptionField::Rounds, t)),
            Press::KefLabelKey(t) => Own::Kef(KefMsg::OptionKey(OptionField::Label, t)),
            Press::CopyShow => Own::CopyShow,
            Press::CopySeedQr => Own::CopySeedQr,
            // A typed key can be a secret: it becomes the withheld message.
            Press::CopyKey(t) => Own::CopyKey(t.key),
            Press::CopyPick(n) => Own::CopyPick(n),
            Press::CopyAt(n) => Own::CopyAt(n),
            Press::CopyField => Own::CopyField,
            Press::CopyPass(p) => Own::CopyPass(p),
            Press::CopyClear => Own::CopyClear,
            Press::CopyCompact(c) => Own::CopyCompact(c),
            Press::CopyBlock(b) => Own::CopyBlock(b),
            Press::CopyRows(r) => Own::CopyRows(r),
            Press::CopyScan => Own::CopyScan,
            Press::CopyKeepWords => Own::CopyKeepWords,
            Press::CopyWhich(p) => Own::CopyWhich(p),
            Press::ShowDescriptor => Own::ShowDescriptor,
            Press::Quick(q) => Own::Quick(q),
        }
    }
}
