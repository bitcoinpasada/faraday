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
    /// The vault's file in Files.
    pub file: FileId,
    /// The file's name.
    pub name: Text,
    /// The vault was just made: it is unlocked once with its passphrase (F301).
    pub made: bool,
    /// The key file's key of a vault just made with a key file, moved in.
    pub parts: Option<UnlockParts>,
    /// A flow waits for the vault: Unlock offers Cancel beside Unlock, which goes back to it.
    pub waits: bool,
}

/// A vault the boot import brought into Files, to unlock with the passphrase typed on the
/// import's page: the wiping text moves in whole, so it is held once and never copied.
pub struct Import {
    /// The vault to open.
    pub open: Open,
    /// The passphrase typed.
    pub passphrase: faraday_kernel::feature::UnlockText,
}

/// The messages of the unlock page.
#[derive(Message)]
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// A key typed on the passphrase.
    #[withheld]
    Key(Key),
    /// A vault to unlock is picked; what an earlier pick held is dropped.
    #[withheld]
    Open(Open),
    /// A vault the boot import brought is unlocked with the passphrase it took: Unlock is picked
    /// for it and pressed. Refused while an unlock is under way, the passphrase wiped.
    #[withheld]
    Import(Box<Import>),
    /// The import's unlock of this file is given up: nothing of it opens, the answer of a job that
    /// runs dropped and wiped.
    Stop(faraday_kernel::FileId),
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
    /// The vault area holds the opened copy unread, older than one seen (VAULT §11): the page asks
    /// **Open this copy?**, and nothing of the passphrase or the file read is kept meanwhile.
    Older(crate::state::Older),
    /// The copy held was let go by the vault area (a lock): the question goes, with the pick.
    OlderEnded,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// A vault opened, for the vault area to keep.
pub struct Opened {
    /// The stretched key.
    pub stretched: Stretched,
    /// The vault's file.
    pub file: FileId,
    /// The file's name.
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
    /// A try that came by the boot import ended with the vault still locked, or was refused
    /// before it began: the import is told why, in the words the page says it in.
    NotOpened(FileId, faraday_kernel::feature::UnlockAnswer),
    /// **Open this copy?** was answered: `true` for **Open**, `false` for **Keep locked** (or
    /// Escape, Back, a press beside the dialog, or the page left), which closes the copy unread.
    Older(bool),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The passphrase's box or eye.
    Pass(faraday_pass_field::Press),
    /// A key typed in the passphrase's box, by the field's own route.
    PassKey(faraday_port::event::Typed),
    /// A file of Files chosen as the key file; the one chosen already is taken away.
    KeyPick(FileId, Text),
    /// Fill the passphrase with the sample's: Practice's **Use faraday**, handed to the host
    /// strip.
    UseFaraday,
    /// Unlock the vault.
    Unlock,
    /// Leave Unlock.
    Back,
    /// **Open this copy?**'s **Open**: the older copy is opened.
    OlderOpen,
    /// **Open this copy?**'s **Keep locked**: the copy closes unread.
    OlderKeep,
}
