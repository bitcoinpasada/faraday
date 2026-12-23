use faraday_kernel::session::FileKind;
use faraday_kernel::{Message, Public};
use faraday_pass_field as pass;
use faraday_port::Failure;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::event::Typed;
use faraday_port::storage::{Codes, StickId};
use faraday_present::Pressed;

/// Which file, of which pressing of Import, an answer is for: it carries what asked, so an
/// answer of an earlier pressing or of another file is dropped.
#[derive(Public, PartialEq, Eq)]
pub struct Reading {
    pub(crate) round: u32,
    pub(crate) name: Text,
}

/// A message to the boot import: a press, a typed key, an answer.
#[derive(Message)]
pub enum Msg {
    /// A press on a drawn control of the list tile or a sheet.
    Press(Press),
    /// A key typed for the vault's passphrase. The character is a secret,
    /// so the variant is withheld from the log.
    #[withheld]
    Key(Typed),
    /// A file Import asked for, read or not.
    #[withheld]
    Read(Reading, Result<Bytes, Failure>),
    /// The codes of a picture Import asked for, read or not.
    #[withheld]
    Codes(Reading, Result<Codes, Failure>),
    /// The vault the import offered was unlocked: the next is offered.
    Unlocked(Text),
    /// The vault owner asks something of that vault over the import's page (**Open this copy?**, or
    /// what it holds to load): nothing of the import is shown until `Unlocked` or `NotUnlocked`.
    Asks(Text),
    /// The vault owner left the vault of this name locked: the page says why under its field, and
    /// the vault is offered again.
    NotUnlocked(Text, Declined),
    /// What this computer has free, MiB, for the pressing of Import that asked: the vault files
    /// that do not fit are not read.
    Memory(Reading, Option<u32>),
    /// Faraday deleted the file of this name on the stick, or wrote over it: the list drops it at
    /// once, and the import ends with none left (`main`'s `import_drop_name`).
    Dropped(StickId, Text),
    /// The import put off by Later is asked for again, from Home's job: its list comes up on
    /// Files once more (`main`'s `boot_import::OPEN`).
    Reopen,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {
            Press::PassKey(t) => Msg::Key(t),
            other => Msg::Press(other),
        }
    }
}

/// A file the stick held, brought in: its bytes are a secret and wipe as they drop.
pub struct Found {
    /// The name it is brought in under.
    pub name: Text,
    /// The file's contents.
    pub bytes: Bytes,
    /// The file of the stick it came from; a picture's codes name their picture.
    pub from: Text,
    /// The words of a seed a picture's code held: a key waits in them.
    pub words: bool,
    /// What its contents are, read once Import had read it (`faraday_secrets::classify`): a
    /// file of one xprv or one hex line is `FileKind::KeyLine`, which the loader leaves to be
    /// opened; a vault is the kind of every file in `Brought::vaults`.
    pub kind: FileKind,
    /// Whether its contents are a secret (`faraday_secrets::exposure`): anyone who has the file
    /// can use what it holds.
    pub secret: bool,
}

/// Why a vault file was not read for memory.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Short {
    /// It needs this many MiB and this many are free.
    Needs {
        /// MiB the file needs.
        need: u32,
        /// MiB free.
        free: u32,
    },
    /// It is over 4 MiB and the computer does not say what it has free.
    Unknown,
}

/// What Import read, handed on whole: the Inbox's loader takes the files, the wallets and keys
/// in them, and the vaults go into Files, locked.
pub struct Brought {
    /// The label of the stick.
    pub label: Text,
    /// The stick the files came from.
    pub stick: StickId,
    /// The plain files, with the words of the seeds the pictures held.
    pub files: Vec<Found>,
    /// The vault files, by their contents: a file the listing did not mark is one when it reads
    /// as one, and a marked file that reads as no vault is in `files`.
    pub vaults: Vec<Found>,
    /// The files of the stick that held a secret, by their contents, each once: the stick's
    /// secrets left on it, which Files notes (`main`'s `unprotected_add`). A picture whose code
    /// held a seed is one.
    pub secrets: Vec<Text>,
    /// No key may load now (the self-test has not passed, or a stick is in): the files that may
    /// hold one load as soon as keys may (`Out::LoadAfterPull`, which names every file of a
    /// kind but `FileKind::KeyLine`). The loader leaves a file of that kind to be opened, as
    /// `main` did: a hex file may be a hash (KEY-FORMS §6.3), neither when Import hands it on
    /// nor at the pull (`main`'s `boot_import/mod.rs:1406` and `:1521`).
    pub keys_wait: bool,
    /// Files Import asked for and could not read.
    pub not_read: usize,
    /// Why a vault file was not read for memory, when one was not (the first such file): what it
    /// needs and what is free (`main`'s toast said it after the count; `short_words` says it).
    pub why: Option<Short>,
}

/// A vault's passphrase, for the vault owner to unlock it with: the field's text moves out whole
/// and the field is left empty, so the typed text is held once and wiped as it drops.
pub struct Unlock {
    /// The vault file's name.
    pub vault: Text,
    /// The passphrase text, moved out of the field.
    pub passphrase: faraday_kernel::feature::UnlockText,
}

/// Why the vault owner left a vault locked.
#[derive(Public)]
pub enum Declined {
    /// The passphrase is wrong.
    Wrong,
    /// The try ended with nothing to say of the vault (another unlock was under way, the page
    /// was left, the lock stopped): the page says nothing and Unlock comes back.
    Ended,
    /// Another refusal, worded by the page.
    Refused(faraday_kernel::feature::UnlockWhy),
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The list is up: Files shows the import's tile in place of the stick's card.
    Listed,
    /// Later: Files goes to Home and the list is kept.
    Later,
    /// What Import read.
    #[withheld]
    Brought(Brought),
    /// Unlock the vault the sheet offers.
    #[withheld]
    Unlock(Unlock),
    /// Cancel while the vault's unlock runs: it is stopped, and opens nothing.
    Stop,
    /// Keys may load now (the self-test passed, no stick in): the seeds of these files, brought in
    /// before, load. A file of one xprv or one hex line is none of them: it is left to be opened,
    /// as `main` did (KEY-FORMS §6.3: a hex file may be a hash).
    LoadAfterPull(Vec<Text>),
    /// The import is over: nothing waits.
    Ended,
    /// The import ended with its last vault open: the wallets it loaded are gone to.
    Landed,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Tick or untick the file of this id.
    Tick(u32),
    /// Untick all while any is ticked; tick all once none is.
    All,
    /// Import: read what is ticked.
    Go,
    /// Later: read nothing, go Home.
    Later,
    /// Unlock the vault offered.
    Submit,
    /// Leave the vault offered locked, and go on.
    Cancel,
    /// The passphrase's box and eye.
    Pass(pass::Press),
    /// A key typed in the passphrase's box, from the route the runtime sends keys through
    /// (04 §12.6.7).
    PassKey(Typed),
    /// Load a picture's code as a key.
    Load,
    /// Leave a picture's code as a file.
    Leave,
}
