use faraday_kernel::session::NoRandomness;
use faraday_kernel::{FileId, Message, Public};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::form::Card;

/// Which of the two files of a made vault went to the Outbox.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The key file drawn for it.
    KeyFile,
    /// The vault.
    Vault,
}

/// The messages of the vault list.
#[derive(Message)]
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// A key typed on Create: the name, or a passphrase.
    #[withheld]
    Key(Key),
    /// The dice entry's Use: the words the rolls made for passphrase `i`, and their bits.
    #[withheld]
    Used(usize, SecretText, f32),
    /// What this computer has free, MiB, when it says.
    Memory(Option<u32>),
    /// What this computer has free at the press of Create, MiB, when it says.
    Checked(Option<u32>),
    /// The randomness a make draws.
    #[withheld]
    Drew(Result<Bytes, NoRandomness>),
    /// The stretch run's answer.
    #[withheld]
    Made(Box<faraday_keys::job::Stretched>),
    /// A file put in the Outbox.
    #[withheld]
    Put(Stage, Result<FileId, faraday_keys::Refusal>),
    /// The chosen key file's bytes, from Files, for the press whose ticket this is.
    #[withheld]
    KeyRead(u32, Result<Bytes, faraday_keys::Refusal>),
    /// The chosen key file's bytes again, for the made vault's one unlock.
    #[withheld]
    KeyAgain(Result<Bytes, faraday_keys::Refusal>),
    /// The chosen key file left Files: nothing is left to do.
    Removed,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// A vault made and put in the Outbox, locked: to be unlocked once with its passphrase (F301).
pub struct Made {
    /// The file's name in the Outbox.
    pub name: Text,
    /// The file's handle.
    pub file: FileId,
    /// The vault's id, which names it in its own document.
    pub id: [u8; 16],
    /// The file's SHA-256: the vault's first copy.
    pub sha: [u8; 32],
    /// The key file's key of a vault made with a key file, moved: not copied.
    pub parts: Option<faraday_keys::UnlockParts>,
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A vault was made and is in the Outbox.
    #[withheld]
    Made(Box<Made>),
    /// A vault file of the list is opened: its handle and name.
    Open(FileId, Text),
    /// A file of Files was chosen as Create's key file: its name, for the vaults' list of key
    /// files used (a stick's Delete files takes a hold for them).
    KeyFileUsed(Text),
    /// Create was left.
    Left,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Create a vault: a blank form.
    Create,
    /// Create's cards.
    Card(Card),
    /// Passphrase `i`'s field or eye.
    Pass(usize, faraday_pass_field::Press),
    /// The key file Create makes.
    KeyMake,
    /// A file of Files chosen as the key file; the one chosen already is taken away.
    KeyFile(FileId, Text),
    /// No key file.
    KeyNone,
    /// Open the dice entry for passphrase `i`.
    Dice(usize),
    /// Close the dice entry.
    DiceClose,
    /// Make the vault.
    Go,
    /// The hold that makes the vault with a key file drawn for it: the key file is saved
    /// without encryption (F129), so only this hold makes such a vault.
    GoHold,
    /// Leave Create.
    Leave,
    /// Open the vault file `FileId`: it is unlocked, or opens if it is.
    Open(FileId),
}
