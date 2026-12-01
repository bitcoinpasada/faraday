use faraday_kernel::{FileId, Message};
use faraday_keys::UnlockParts;
use faraday_keys::job::Stretched;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::Text;

use crate::problem::Problem;

/// The vault to unlock, as the vault area hands it over: the list's Open, or a vault just made.
pub struct Open {
    pub file: FileId,
    pub name: Text,
    /// The vault was just made: it is unlocked once with its passphrase (F301).
    pub made: bool,
    /// The key file's key of a vault just made with a key file, moved in.
    pub parts: Option<UnlockParts>,
}

#[derive(Message)]
pub enum Msg {
    Press(Press),
    /// A key typed on the passphrase.
    #[withheld]
    Key(Key),
    /// A vault to unlock is picked; what an earlier pick held is dropped.
    #[withheld]
    Open(Open),
    /// What this computer has free at the press, MiB, when it says.
    Checked(Option<u32>),
    /// What this computer has free once the copies are held, MiB, when it says: the job's limits.
    Room(Option<u32>),
    /// The vault file's bytes, from Files.
    #[withheld]
    Vault(Result<Bytes, faraday_keys::Refusal>),
    /// The chosen key file's bytes, from Files.
    #[withheld]
    KeyFile(Result<Bytes, faraday_keys::Refusal>),
    /// The stretch run's answer.
    #[withheld]
    Opened(u32, Box<Stretched>),
    /// The vault area could not keep the opened vault.
    #[withheld]
    Refused(Problem),
    /// The vault area kept the opened vault: nothing of the unlock is remembered.
    Kept,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// A vault opened, for the vault area to keep.
pub struct Opened {
    pub stretched: Stretched,
    pub file: FileId,
    pub name: Text,
    /// The key file chosen, which leaves Files once the vault has opened with it.
    pub key_file: Option<FileId>,
    /// The SHA-256 of the file it was opened from: a copy of the vault the area records.
    pub sha: Option<[u8; 32]>,
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A vault opened.
    #[withheld]
    Opened(Box<Opened>),
    /// Unlock was left.
    Left,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The passphrase's box or eye.
    Pass(faraday_pass_field::Press),
    /// A file of Files chosen as the key file; the one chosen already is taken away.
    KeyPick(FileId, Text),
    /// Unlock the vault.
    Unlock,
    /// Leave Unlock.
    Back,
}
