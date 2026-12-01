use faraday_kernel::{Gate, Message, Public, ScanFor};
use faraday_pass_field as pass;
use faraday_port::Failure;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_port::storage::{Codes, StickId};
use faraday_present::Pressed;

/// Which file, of which pressing of Import, an answer is for: it carries what asked, so an
/// answer of an earlier pressing or of another file is dropped.
#[derive(Public, PartialEq, Eq)]
pub struct Reading {
    pub(crate) round: u32,
    pub(crate) name: Text,
}

#[derive(Message)]
pub enum Msg {
    Press(Press),
    /// A key of the computer's keyboard, for the vault's passphrase. The character is a secret,
    /// so the variant is withheld from the log.
    #[withheld]
    Key(Key),
    /// A file Import asked for, read or not.
    #[withheld]
    Read(Reading, Result<Bytes, Failure>),
    /// The codes of a picture Import asked for, read or not.
    #[withheld]
    Codes(Reading, Result<Codes, Failure>),
    /// The vault the import offered was unlocked: the next is offered.
    Unlocked(Text),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// A file the stick held, brought in: its bytes are a secret and wipe as they drop.
pub struct Found {
    /// The name it is brought in under.
    pub name: Text,
    pub bytes: Bytes,
    /// The file of the stick it came from; a picture's codes name their picture.
    pub from: Text,
    /// The words of a seed a picture's code held: a key waits in them.
    pub words: bool,
}

/// What Import read, handed on whole: the Inbox's loader takes the files, the wallets and keys
/// in them, and the vaults go into Files, locked.
pub struct Brought {
    pub label: Text,
    pub stick: StickId,
    /// The plain files, with the words of the seeds the pictures held.
    pub files: Vec<Found>,
    /// The vault files.
    pub vaults: Vec<Found>,
    /// A stick is still in: no key loads now, and the files that may hold one load as it is
    /// pulled (`Out::LoadAfterPull`).
    pub keys_wait: bool,
    /// Files Import asked for and could not read.
    pub not_read: usize,
}

/// A vault's passphrase, for the vault owner to unlock it with: the field that holds it moves
/// whole, so the typed text is never copied out of its part.
pub struct Unlock {
    /// The vault file's name.
    pub vault: Text,
    pub passphrase: pass::State,
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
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
    /// The stick was pulled: the seeds of these files, brought in with it in, load now.
    LoadAfterPull(Vec<Text>),
    /// The import is over: nothing waits.
    Ended,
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
    /// Load a picture's code as a key.
    Load,
    /// Leave a picture's code as a file.
    Leave,
}
