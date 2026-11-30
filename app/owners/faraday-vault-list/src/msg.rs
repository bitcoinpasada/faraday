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

#[derive(Message)]
pub enum Msg {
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
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A vault was made and is in the Outbox, locked: the file's name, to be unlocked once with
    /// its passphrase (F301).
    Made(Text),
    /// Faraday Demo's sample vault was asked for (the product puts it in Files).
    UseSample,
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
    /// No key file.
    KeyNone,
    /// Open the dice entry for passphrase `i`.
    Dice(usize),
    /// Close the dice entry.
    DiceClose,
    /// Faraday Demo's sample vault, offered while no vault is in Files.
    UseSample,
    /// Make the vault.
    Go,
    /// Leave Create.
    Leave,
}
