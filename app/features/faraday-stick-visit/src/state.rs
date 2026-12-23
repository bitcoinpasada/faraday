use std::collections::VecDeque;

use faraday_kernel::{AtLock, CarryValue, FileId, Public, Underway, Waiting, plain_at_lock};
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{Sha256, StickId, StickInfo};
use faraday_port::values::Medium;
use faraday_text::Text;

use crate::same::SameFiles;
use crate::wait::WriteWait;

/// Where a visit began: from Add a key a visit goes whether or not a secret is held (the key file
/// loads at the pull); from any other page only when none is.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The visit began from Add a key.
    AddKey,
    /// The visit began from another page.
    Elsewhere,
}

/// A sheet this feature raises.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Sheet {
    /// Already on the stick: Replace, Keep both, Cancel.
    Taken,
    /// A vault's name is taken on the stick: Overwrite held, Beside, Cancel.
    NameTaken,
    /// The process is not clean: nothing is written until it locks.
    WriteOut,
    /// What needs the stick out.
    Pull,
    /// A file's menu on the stick (F54): Rename, Delete from the stick, Details, Cancel.
    File,
    /// The Rename popup of a file on the stick.
    Rename,
    /// The Details sheet of a file on the stick: its name, kind, size and SHA-256.
    Details,
    /// The Rename popup of the stick's own name, its FAT label.
    StickName,
}

/// The Rename popup of a stick's own name: the stick it was opened on and the label typed. The
/// stick's name is no secret; a lock loses what was typed.
#[derive(AtLock)]
pub(crate) struct Naming {
    #[lock(public)]
    pub(crate) stick: StickId,
    #[lock(session)]
    pub(crate) typed: Text,
    /// A name being typed is something a lock loses for as long as the popup is up.
    #[lock(session)]
    pub(crate) underway: Underway,
}

/// The Rename popup of a file on a stick: the stick it was opened on, the file's name, and the
/// name before its extension, typed. The extension stays as it is. A file's name is no secret; a
/// lock loses what was typed.
#[derive(AtLock)]
pub(crate) struct Renaming {
    #[lock(public)]
    pub(crate) stick: StickId,
    #[lock(public)]
    pub(crate) from: Text,
    #[lock(session)]
    pub(crate) stem: faraday_text_field::Plain,
    #[lock(public)]
    pub(crate) ext: Text,
    /// A name being typed is something a lock loses for as long as the popup is up.
    #[lock(session)]
    pub(crate) underway: Underway,
}

/// Why the disk process did not hash a file, as it said (the port's own failure, which is not
/// `Public`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NotHashed(pub(crate) Failure);

plain_at_lock!(NotHashed);

/// The Details sheet of a file on a stick: its size from the listing and what the disk process's
/// hash of the whole file gave (never the bytes, which stay on the stick). Nothing of it is secret.
#[derive(AtLock)]
pub(crate) struct Detailing {
    #[lock(public)]
    pub(crate) stick: StickId,
    #[lock(public)]
    pub(crate) name: Text,
    #[lock(public)]
    pub(crate) size: u64,
    #[lock(public)]
    pub(crate) sha: Option<Sha256>,
    /// Why the file was not hashed.
    #[lock(session)]
    pub(crate) why: Option<NotHashed>,
}

/// Why a read or a write failed, as the person is told.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
pub enum Why {
    /// The stick has no room left.
    NoRoom,
    /// The stick is read-only.
    ReadOnly,
    /// The file is larger than the stick takes.
    TooLarge,
    /// The stick or the file went.
    Gone,
    /// Any other failure.
    Other,
}

/// The stick a write is planned for, and whose write it is.
#[derive(Public)]
pub(crate) struct PlanTo {
    /// The stick's identity (`stick_identity`).
    pub(crate) stick: Text,
    /// Its label, for the Write out sheet; none where it is not in.
    pub(crate) label: Text,
    /// Finish's Lock and write, which asks the lock once its write is kept.
    pub(crate) spend: bool,
}

/// A picture's code waiting for Load or Leave: 16 or 32 bytes of text that also read as a
/// CompactSeedQR (`main`'s `text_ask`).
#[derive(AtLock)]
pub(crate) struct TextAsk {
    /// The picture: its batch, its stick and its name.
    #[lock(public)]
    pub(crate) of: Ask,
    /// The code's bytes, wiped when answered.
    #[lock(typed)]
    pub(crate) code: Bytes,
}

/// What an answer is for: the batch that asked, the stick and the file. An answer to an ask that
/// is no longer waited for is dropped.
#[derive(Public, PartialEq, Eq)]
pub struct Ask {
    /// The ticket of the batch that asked.
    pub ticket: u32,
    /// The stick the file is on.
    pub stick: StickId,
    /// The file's name.
    pub name: Text,
}

/// A stick file asked for and not yet answered, with what the press that asked it wanted: the
/// ticks may have changed, or another stick be shown, by the time it is answered.
#[derive(Public)]
pub(crate) struct Reading {
    /// What was asked, which the answer carries.
    pub(crate) ask: Ask,
    /// The person ticked the file themselves.
    pub(crate) own: bool,
    /// Import and load asked for it: it loads at the pull.
    pub(crate) load: bool,
    /// The person took its tick off since: it does not come in.
    pub(crate) unticked: bool,
}

/// The one PSBT Import and sign copies: whichever stick's file of its name is answered first, only
/// this one's review opens.
#[derive(Public)]
pub(crate) struct Signing {
    /// The stick it was pressed on.
    pub(crate) stick: StickId,
    /// The PSBT's name there.
    pub(crate) name: Text,
    /// That stick's identity (`stick_identity`), which the review is given.
    pub(crate) from: Text,
}

/// A file written and the ask that wrote it: the answer finds the file in flight by its handle,
/// since an Outbox file and an Inbox file may have one name.
#[derive(Public, PartialEq, Eq)]
pub struct Sent {
    /// The ask that wrote the file.
    pub ask: Ask,
    /// The file written.
    pub file: FileId,
}

/// A file the visit sends: where it is held and which it is.
#[derive(Public, PartialEq, Eq)]
pub struct Send {
    /// The ask the file belongs to.
    pub ask: Ask,
    /// The file's handle.
    pub id: FileId,
    /// A copy from the Inbox, which stays there when written.
    pub inbox: bool,
    /// What the answer to this file's bytes is for.
    pub then: Then,
}

/// What a file's bytes, once taken from its owner, are for.
#[derive(Public, PartialEq, Eq)]
pub enum Then {
    /// Written to the stick; `replace` over a file of its name (a vault's: over the same vault),
    /// and whether it is a vault, whose taken name the disk process asks about.
    /// `expect` is the SHA-256 a kept write named for this file: the bytes must match it.
    Write {
        /// Whether the write goes over a file of its name.
        replace: bool,
        /// Whether the file is a vault.
        vault: bool,
        /// The SHA-256 the bytes must match, if one was named.
        expect: Option<[u8; 32]>,
    },
    /// Hashed for the "Lock and write" a take-away's write asks for through the lock.
    Plan,
    /// Written again after the name-taken sheet's answer: the bytes must still be those first sent.
    Again {
        /// The SHA-256 of the bytes first sent.
        sent: Sha256,
        /// The answer to the name-taken sheet.
        on_taken: Answer,
    },
    /// Compared with the stick's file of this name and size, whose hash came.
    Compare {
        /// The SHA-256 of the stick's file.
        sha: Sha256,
        /// The size of the stick's file.
        size: u64,
    },
}

/// The name-taken sheet's answer.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Save beside the file of that name, under a free name.
    Beside,
    /// Write over the file of that name, whose SHA-256 this is.
    Over(Sha256),
}

/// A file of the write under way: where it is held and the hash of the bytes sent.
#[derive(Public, PartialEq, Eq)]
pub struct Sending {
    /// The ask that wrote it, which the answer carries.
    pub ask: Ask,
    /// The file's handle.
    pub id: FileId,
    /// The write was a take-away's, for its receipt.
    pub by_flow: bool,
    /// Whether the file is the Inbox's copy.
    pub inbox: bool,
    /// The SHA-256 of the bytes sent.
    pub sha: Sha256,
    /// The size of the bytes sent.
    pub size: u64,
    /// The bytes are a vault file's: once written, the vault owner is told the stick holds them.
    pub vault: bool,
    /// The file is an unprotected secret: once written, the stick's notice names it, though the
    /// file may have left Faraday by then, written to another stick first.
    pub secret: bool,
}

impl Sending {
    /// The hash its receipt keeps: none for a secret. A vault is sealed, though its file be no
    /// longer listed.
    pub(crate) fn kept_sha(&self) -> Option<Sha256> {
        (self.vault || !self.secret).then_some(self.sha)
    }
}

/// One row of the Already on the stick sheet: a file whose name is taken, and the name Keep both
/// writes it under.
#[derive(Public, PartialEq, Eq)]
pub struct Taken {
    /// The name the file has on the stick.
    pub name: Text,
    /// The name Keep both writes it under.
    pub keep_as: Text,
}

/// The secret files this session left unprotected on one stick: its notice on the visit, by
/// names only (`main`'s `Unprotected`).
#[derive(Public, PartialEq, Eq)]
pub struct Unprotected {
    /// The stick the files are on.
    pub stick: StickId,
    /// The stick's label.
    pub label: Text,
    /// The names, each once, in the order they came.
    pub names: Vec<Text>,
}

impl Unprotected {
    /// Adds the names that are not here, and the label the stick has now.
    pub fn add(&mut self, label: Text, names: Vec<Text>) {
        self.label = label;
        for name in names {
            if !self.names.contains(&name) {
                self.names.push(name);
            }
        }
    }
}

/// A vault's write the disk process refused for its name, waiting for the person's answer.
#[derive(Public, PartialEq, Eq)]
pub struct NameTaken {
    /// The stick the write is for.
    pub stick: StickId,
    /// The name the vault is written under.
    pub name: Text,
    /// The file on the stick that has the name.
    pub on_stick: Text,
    /// That file's SHA-256, when it could be read.
    pub sha: Option<Sha256>,
    /// The SHA-256 of the bytes the write sent, which the answer sends again.
    pub sent: Option<Sha256>,
    /// The file the write sent, and whether it came from the Inbox: the answer sends that one
    /// again, not another file of the same name in the other box.
    pub id: FileId,
    /// Whether the file came from the Inbox.
    pub inbox: bool,
    /// The free name Save beside writes it under.
    pub beside: Text,
    /// The name of the other vault the file on the stick is, where the session has seen both it
    /// and the bytes sent as copies of two different vaults (`main`'s `vault_taken_other`).
    pub other: Option<Text>,
}

plain_at_lock!(Logged);

/// One line of what the last write, copy, delete or zeroing did. Not `Public`: a failure is the
/// port's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Logged {
    /// A file read as a secret that the person did not tick: not copied.
    NotCopied(Text),
    /// A picture copied in whose codes could not be read: it came in as a file.
    NoCode(Text),
    /// A picture's SeedQR, copied in as its words (the picture's name, the words file's name):
    /// its key loads when the stick is pulled.
    SeedQr(Text, Text),
    /// What a picture's codes held, put in Files (the picture's name, the file's name).
    ReadInto(Text, Text),
    /// A picture whose code was not loaded as a key (**Leave as a file**): it came in as a file.
    Left(Text),
    /// A picture whose codes made nothing, with what the scan last said of them, if anything.
    Unread(Text, Option<faraday_scan_part::Note>),
    /// A read that failed.
    NotRead(Text, Why),
    /// A file kept in Files under another name, as Files held a different file under its own
    /// (the name it had on the stick, the name it was kept as).
    KeptAs(Text, Text),
    /// A file was written, under the name it was written as.
    Wrote {
        /// The file's name.
        name: Text,
        /// The name it was written as.
        wrote_as: Text,
    },
    /// A file that was not written, and why.
    NotWritten(Text, Why),
    /// A write given up: the name was taken and the answer was Cancel, or the stick was pulled.
    Given(Text),
    /// A file deleted with its bytes overwritten first.
    Deleted(Text),
    /// A file whose name was removed and whose bytes were left.
    NameOnly(Text),
    /// A file that could not be deleted, and why.
    NotDeleted(Text, Failure),
    /// The free space of the stick (by its label) was zeroed.
    FreeZeroed(Text),
    /// The whole partition of the stick (by its label) was zeroed once.
    PartitionZeroed(Text),
    /// The whole partition of the stick (by its label) was zeroed this many times.
    PartitionPasses(Text, u8),
    /// Zeroing stopped at this percent, asked to.
    Stopped(u32),
    /// Zeroing stopped at this percent because the stick was pulled.
    StoppedPulled(u32, Medium),
    /// Zeroing stopped at this percent because a step failed.
    StoppedFailed(u32, Failure),
    /// A file renamed on the stick (its name before, its name now).
    Renamed(Text, Text),
    /// A rename refused: another file of the stick has the name.
    RenameTaken(Text),
    /// A rename refused: the file under the name is a copy of the same vault.
    RenameSameVault(Text),
    /// A file not renamed, and why.
    NotRenamed(Text, Failure),
    /// The stick was named (its label as FAT keeps it).
    StickNamed(Text),
    /// The stick's name was taken away.
    StickUnnamed,
    /// The disk process refused the name as one FAT cannot hold.
    StickNameInvalid,
    /// The stick was not named, and why.
    StickNotNamed(Failure),
}

/// One file of the last write: what became of it.
#[derive(Public, CarryValue, PartialEq, Eq)]
pub struct Receipted {
    /// The file's name.
    pub name: Text,
    /// The SHA-256 of the bytes written; none for a secret, as a receipt crosses a lock and the
    /// hash of a seed's words or of a passphrase is derived from it (`main`'s `hash_to_keep`).
    pub sha: Option<Sha256>,
    /// Why it was not written, when it was not; else written, read back and matched.
    pub failed: Option<Why>,
}

/// What the last write wrote, kept across a lock until power-off: "Written to STICK at 14:02" and
/// a row per file. The next write replaces it.
#[derive(Public, CarryValue, PartialEq, Eq)]
pub struct Receipt {
    /// The write that made it, by its ticket; none for one a lock carried, as no write of this
    /// process made it.
    #[carry(skip)]
    pub ticket: Option<u32>,
    /// The stick it wrote to.
    pub stick: StickId,
    /// The stick's label.
    pub label: Text,
    /// When the first answer came, Unix seconds, when the clock is known.
    pub at: Option<u64>,
    /// One row for each file of the write.
    pub files: Vec<Receipted>,
    /// The write was a take-away's: its files are not what a later visit's vault goes over.
    pub by_flow: bool,
}

/// The stick visit. File bytes travel in a message and are gone with it, and names and hashes are
/// public; it holds a secret only in `asks` and `pictures`, a picture's code on its way, which a
/// lock wipes. A lock ends the process; what crosses it is the write
/// waiting, the last write's receipt and the names the person gave (`carry`).
#[derive(AtLock)]
pub struct State {
    /// The sticks listed when the facts were last read.
    #[lock(public)]
    pub(crate) seen: Vec<StickId>,
    /// A stick (or storage the kernel shows) arrived while the camera was on: held back, and taken
    /// as arriving once the camera is off.
    #[lock(public)]
    pub(crate) held: bool,
    /// The camera is on, reading codes (told by the page that holds it).
    #[lock(public)]
    pub(crate) camera: bool,
    /// A clean process has looked at the boot stick this power-on; a lock carries it.
    #[lock(public)]
    pub(crate) looked: bool,
    /// The stick shown, by index.
    #[lock(public)]
    pub(crate) shown: usize,
    /// The stick's file whose menu is up, with the stick it was opened on.
    #[lock(public)]
    pub(crate) menu: Option<(StickId, Text)>,
    /// The Rename popup of a stick's file, while it is up.
    #[lock(session)]
    pub(crate) rename: Option<Renaming>,
    /// The Rename popup of the stick's own name, while it is up.
    #[lock(session)]
    pub(crate) naming: Option<Naming>,
    /// The Details sheet of a stick's file, while it is up.
    #[lock(session)]
    pub(crate) details: Option<Detailing>,
    /// The hash the Details sheet asked and not answered: one counter for every sheet, so an
    /// answer for a sheet since closed is dropped.
    #[lock(public)]
    pub(crate) hashing: Waiting,
    /// The visit is Add a key's: Import is Import and load, and the key it brings goes where Add a
    /// key's would. Until the pull, or Files is left (`main`'s `for_key`).
    #[lock(public)]
    pub(crate) for_key: bool,
    /// The sheet this feature has up.
    #[lock(public)]
    pub(crate) sheet: Option<Sheet>,
    /// Outbox files chosen to write, by name.
    #[lock(public)]
    pub(crate) out: Vec<Text>,
    /// Stick files chosen to copy, by name.
    #[lock(public)]
    pub(crate) inn: Vec<Text>,
    /// The stick files the person ticked themselves, as opposed to the visit's defaults.
    #[lock(public)]
    pub(crate) inn_own: Vec<Text>,
    /// The Inbox files Import and load brought, loaded when the last stick goes.
    #[lock(public)]
    pub(crate) load_after: Vec<FileId>,
    /// The Inbox files Import and load brought whose stick went before the self-test passed:
    /// handed on to load once keys may load (`Out::Load`).
    #[lock(public)]
    pub(crate) load_waits: Vec<FileId>,
    /// The one PSBT the last Import and sign copies: once the Inbox holds it, the parent opens its
    /// review (`Out::Sign`).
    #[lock(public)]
    pub(crate) sign: Option<Signing>,
    /// The settings file's row as the person set it, or none for its default: ticked on the boot
    /// stick, unticked on another (its row stands while a choice differs from the boot stick's
    /// file; `main`'s `visit_settings_on`).
    #[lock(public)]
    pub(crate) settings: Option<bool>,
    /// The settings file's write asked of the parent by the last Write (`Out::Settings`): the
    /// write's ticket, the stick shown then and the file's name.
    #[lock(public)]
    pub(crate) settings_write: Option<Ask>,
    /// Stick files asked for and not yet answered, of the sticks still in.
    #[lock(public)]
    pub(crate) reading: Vec<Reading>,
    /// Inbox files chosen to write.
    #[lock(public)]
    pub(crate) from_inbox: Vec<Text>,
    /// What the last write, copy, delete or zeroing did. A lock drops it, as the vector it is
    /// (a failure in it is the port's own, which is not `Public`).
    #[lock(session)]
    pub(crate) log: Vec<Logged>,
    /// The secret files left unprotected on each stick, noted for its card.
    #[lock(public)]
    pub(crate) unprotected: Vec<Unprotected>,
    /// What the last write wrote. A lock carries it.
    #[lock(public)]
    pub(crate) receipt: Option<Receipt>,
    /// The files For the stick the person renamed, by their new names, until a write puts each on
    /// a stick or it leaves the Outbox: that write tells the disk process so, and a vault going
    /// over its same vault there takes the new name. Any other stick keeps its own name for it
    /// (`main`'s `renamed`). A lock carries them.
    #[lock(public)]
    pub(crate) renamed: Vec<Text>,
    /// The files the write would write whose names are taken, while the sheet asks.
    #[lock(public)]
    pub(crate) taken: Vec<Taken>,
    /// The stick that sheet asks about: it goes with it.
    #[lock(public)]
    pub(crate) taken_on: Option<StickId>,
    /// The vault writes refused for their names; the first is on the sheet.
    #[lock(public)]
    pub(crate) names: VecDeque<NameTaken>,
    /// The names the write under way wrote, each with its stick, for the free name the sheet
    /// offers.
    #[lock(public)]
    pub(crate) wrote: Vec<(StickId, Text)>,
    /// The batch of reads that asked, which tells one ask of a file from another.
    #[lock(public)]
    pub(crate) ticket: u32,
    /// The batch of writes that asked: bytes taken for another are not written.
    #[lock(public)]
    pub(crate) write_ticket: u32,
    /// The write of that batch is a take-away's, for its receipt.
    #[lock(public)]
    pub(crate) write_by_flow: bool,
    /// The files sent to a stick and not yet answered, whichever Write sent them: one of them is
    /// not sent again to that stick meanwhile.
    #[lock(public)]
    pub(crate) sending: Vec<Sending>,
    /// The kernel shows storage attached, listed or not.
    #[lock(public)]
    pub(crate) attached: bool,
    /// The files known the same in Faraday and on a stick.
    #[lock(public)]
    pub(crate) same: SameFiles,
    /// The listing the same-files asks were made against: a stick leaving bumps it, and an answer
    /// carrying another is dropped.
    #[lock(public)]
    pub(crate) same_ticket: u32,
    /// The take-away's own file names while its write waits on the Already on the stick sheet.
    #[lock(public)]
    pub(crate) scope: Option<Vec<Text>>,
    /// The hashes a kept write named, by file, until the write is sent.
    #[lock(public)]
    pub(crate) expect: Vec<(Text, [u8; 32])>,
    /// The batch of hashes asked for a "Lock and write": an answer carrying another is dropped.
    #[lock(public)]
    pub(crate) plan_ticket: u32,
    /// The stick a "Lock and write" is planned for.
    #[lock(public)]
    pub(crate) plan_to: Option<PlanTo>,
    /// The write under way, or the last one, was a spend's own, kept through the lock: once it is
    /// on the stick and checked, the page ends on the end card (`main`'s `signed_end`).
    #[lock(public)]
    pub(crate) signed_end: bool,
    /// The names a "Lock and write" asked hashes of, and the hashes that came, by name.
    #[lock(public)]
    pub(crate) plan_names: Vec<Text>,
    #[lock(public)]
    pub(crate) plan: Vec<(Text, [u8; 32])>,
    /// A "Lock and write" was pressed: kept across the lock now coming.
    #[lock(public)]
    pub(crate) lock_to_write: Option<WriteWait>,
    /// The lock was "Lock and write": the stick it names is written at once when it comes.
    #[lock(public)]
    pub(crate) write_waiting: Option<WriteWait>,
    /// The scan the pictures copied in are read through, as the camera reads (`main`'s
    /// `pictures_scan`): a transfer in parts may span several pictures, and a part read is a
    /// secret on its way until the transfer is whole or the lock wipes it.
    #[lock(typed)]
    pub(crate) pictures: faraday_scan_part::State,
    /// The pictures' codes waiting for Load or Leave, in turn: the first is the one the sheet
    /// asks about, over any other sheet of the visit, which is back once the last is answered.
    #[lock(typed)]
    pub(crate) asks: Vec<TextAsk>,
}

impl State {
    /// Whether the settings file's row is ticked, for the stick shown.
    pub(crate) fn settings_on(&self, view: &faraday_kernel::View<'_>) -> bool {
        self.settings_for(view, view.facts.sticks.listed.get(self.shown))
    }

    /// Whether the settings file goes to `stick`: never while no choice differs from the boot
    /// stick's file; otherwise as the person set it, or by default on the boot stick (`main`'s
    /// `visit_settings_on`).
    pub(crate) fn settings_for(
        &self,
        view: &faraday_kernel::View<'_>,
        stick: Option<&StickInfo>,
    ) -> bool {
        view.settings.differs_from_stick
            && self
                .settings
                .unwrap_or_else(|| stick.is_some_and(|s| s.boot))
    }

    /// What the last write of this power-on did, for Home's job "Written to {stick}".
    #[must_use]
    pub fn last_write(&self) -> Option<&Receipt> {
        self.receipt.as_ref()
    }

    /// Whether the last write wrote the file named `name` and read it back matching (`main`'s
    /// `Receipt::wrote`): a vault so written is the one a pull unlocks.
    #[must_use]
    pub fn wrote(&self, name: &str) -> bool {
        self.wrote_as(name).is_some()
    }

    /// The label of the stick the last write wrote the file named `name` to, read back matching,
    /// and the SHA-256 of the bytes it wrote (none for a secret).
    #[must_use]
    pub fn wrote_as(&self, name: &str) -> Option<(&Text, Option<&Sha256>)> {
        let r = self.receipt.as_ref()?;
        r.files
            .iter()
            .find(|f| f.failed.is_none() && faraday_fat::same_name(&f.name, name))
            .map(|f| (&r.label, f.sha.as_ref()))
    }

    /// The file of a stick the visit's popup or menu is for, the popup's first: what a parent
    /// that knows which files are in use refuses a press for.
    #[must_use]
    pub fn file_in_play(&self) -> Option<(&StickId, &Text)> {
        let rename = self.rename.as_ref().map(|r| (&r.stick, &r.from));
        rename.or(self.menu.as_ref().map(|(s, n)| (s, n)))
    }

    /// Whether the Rename popup of a stick's file is up: the keys typed are its name's, and
    /// Enter renames.
    #[must_use]
    pub fn renaming(&self) -> bool {
        self.asks.is_empty() && self.sheet == Some(Sheet::Rename) && self.rename.is_some()
    }

    /// Whether the stick's own Rename popup is up: the keys typed are its label's.
    #[must_use]
    pub fn naming(&self) -> bool {
        self.asks.is_empty() && self.sheet == Some(Sheet::StickName) && self.naming.is_some()
    }

    pub(crate) fn new(write_waiting: Option<WriteWait>) -> State {
        let lock_to_write = None;
        State {
            seen: Vec::new(),
            held: false,
            camera: false,
            looked: false,
            shown: 0,
            menu: None,
            rename: None,
            naming: None,
            details: None,
            hashing: Waiting::default(),
            for_key: false,
            sheet: None,
            out: Vec::new(),
            inn: Vec::new(),
            inn_own: Vec::new(),
            load_after: Vec::new(),
            load_waits: Vec::new(),
            pictures: faraday_scan_part::State::new(),
            asks: Vec::new(),
            sign: None,
            settings: None,
            settings_write: None,
            reading: Vec::new(),
            from_inbox: Vec::new(),
            log: Vec::new(),
            unprotected: Vec::new(),
            receipt: None,
            renamed: Vec::new(),
            taken: Vec::new(),
            taken_on: None,
            names: VecDeque::new(),
            wrote: Vec::new(),
            ticket: 0,
            write_ticket: 0,
            write_by_flow: false,
            sending: Vec::new(),
            attached: false,
            same: SameFiles::default(),
            same_ticket: 0,
            scope: None,
            expect: Vec::new(),
            plan_ticket: 0,
            plan_to: None,
            signed_end: false,
            plan_names: Vec::new(),
            plan: Vec::new(),
            lock_to_write,
            write_waiting,
        }
    }
}
