use faraday_dice::Pad;
use faraday_kernel::session::NoRandomness;
use faraday_kernel::{Ending, FileId, FlowMsg, Message, Public};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::{FlowPress, Pressed};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::form::{Card, Step};

/// Which of the two files of a made vault went to the Outbox.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The key file drawn for it.
    KeyFile,
    /// The vault.
    Vault,
}

/// The messages of the vault list: the list's own, and Make a new vault's, a step flow.
#[derive(Message)]
pub enum Msg {
    /// A press on the list.
    Press(Press),
    /// Make a new vault for an item that waits for it: its page's title, where it has a public
    /// one, for the card's "Then:" chip (VAULT §7.2).
    CreateThen(Option<Text>),
    /// Make a new vault for a backup flow: a blank form with this name.
    CreateNamed(Text),
    /// A key typed on Make a new vault: the name, or a passphrase.
    #[withheld]
    Key(Key),
    /// A message of Make a new vault.
    Flow(FlowMsg<Step, Own>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {
            Press::Flow(p) => Msg::Flow(p.into()),
            other => Msg::Press(other),
        }
    }
}

/// Make a new vault's own messages: its card's presses and the answers to what it asked.
#[derive(Message)]
pub enum Own {
    /// A blank form, on the first passphrase; for an item that waits for the vault, its public
    /// title where it has one (`Some(None)` for an item without one).
    Begin(Option<Option<Text>>),
    /// A blank form as `Begin` opens, with this name.
    BeginNamed(Text),
    /// A press on the step's card.
    Press(CreatePress),
    /// A press on the dice entry, whose rolls are the passphrase.
    #[withheld]
    Pad(Pad),
    /// A key typed: the name, or a passphrase.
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

impl From<CreatePress> for Own {
    fn from(press: CreatePress) -> Own {
        match press {
            CreatePress::Pad(pad) => Own::Pad(pad),
            press => Own::Press(press),
        }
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
    /// Generate with dice pressed for a passphrase: the composite opens the dice entry for it.
    Dice(usize),
    /// A press on the dice entry, which the composite hosts.
    #[withheld]
    Pad(Pad),
    /// Make a new vault was left, by Back, Cancel or its chip.
    Left,
    /// Save under a key's row of Vaults' pane: the session key, by its handle and the fingerprint
    /// it was marked with, saved into the one open vault.
    SaveKey(faraday_kernel::KeyId, faraday_bip::keys::Fingerprint),
    /// Save under a wallet's row of Vaults' pane: the session wallet, by its handle, saved into
    /// the one open vault.
    SaveWallet(faraday_kernel::WalletId),
}

impl From<Ending> for Out {
    fn from(_: Ending) -> Out {
        Out::Left
    }
}

/// What a press on the list sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Make a new vault: a blank form.
    Create,
    /// Open the vault file `FileId`: it is unlocked, or opens if it is.
    Open(FileId),
    /// Lock on the card of the vault open from file `FileId`: the app's Lock, which asks first on
    /// its Lock sheet and seals every open vault, as Files' Lock on that file does. The frame's:
    /// the root sends it to the power feature; the list does nothing.
    Lock(FileId),
    /// A press on Make a new vault, a step flow.
    Flow(FlowPress<Step, CreatePress>),
    /// A press on the session pane or the one search beside the list: the frame's, which acts
    /// on it (`docs/SESSION-PANE.md` §1); the list does nothing.
    Session(faraday_present::SessionPress),
    /// Save under a key's row "Not saved" of the pane: the key, by its handle and fingerprint,
    /// into the one open vault (`docs/SESSION-PANE.md` §2).
    SaveKey(faraday_kernel::KeyId, faraday_bip::keys::Fingerprint),
    /// Save under a wallet's row "Not saved" of the pane: the wallet, by its handle, into the one
    /// open vault (`docs/SESSION-PANE.md` §2).
    SaveWallet(faraday_kernel::WalletId),
}

impl Press {
    /// The list the dice entry reads (its place among the entry's lists) and the place of the word
    /// pressed, where this press is a word the rolls made: the frame opens the word list at it.
    #[must_use]
    pub fn dice_word(&self) -> Option<(u8, u16)> {
        match self {
            Press::Flow(FlowPress::Own(CreatePress::Pad(Pad::Word(list, word)))) => {
                Some((*list, *word))
            }
            _ => None,
        }
    }
}

/// What a press on Make a new vault's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum CreatePress {
    /// A press on a step's card.
    Card(Card),
    /// Passphrase `i`'s field or eye.
    Pass(usize, faraday_pass_field::Press),
    /// A key typed in a passphrase's box, by the field's own route.
    PassKey(faraday_port::event::Typed),
    /// A press on the name: the caret goes where it landed (the text-field part's own press).
    Name(faraday_text_field::Press),
    /// A key typed in the name's field.
    NameKey(faraday_port::event::Typed),
    /// **Add a key file**: its dialog.
    KeyAsk,
    /// The dialog's **Choose a file**: the files of Files that are not vaults.
    KeyChoose,
    /// The dialog's **Cancel**: no key file is changed.
    KeyCancel,
    /// The key file Create makes.
    KeyMake,
    /// A file of Files chosen as the key file; the one chosen already is taken away.
    KeyFile(FileId, Text),
    /// No key file: **Remove key file**.
    KeyNone,
    /// Open the dice entry for passphrase `i`.
    Dice(usize),
    /// A press on the dice entry: a face rolled, its list, Use, Cancel or the roller.
    Pad(Pad),
    /// The hold that makes the vault with a key file drawn for it: the key file is saved
    /// without encryption (F129), so only this hold makes such a vault.
    GoHold,
    /// The "Then:" chip: back to the item's page that waits for the vault.
    Then,
}
