use faraday_kernel::{Message, ScanFor};
use faraday_pass_field as pass;
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;
use faraday_ways_in as ways;

use crate::Page;
use crate::account::Account;

#[derive(Message)]
pub enum Msg {
    Press(Press),
    /// A key typed: a word, a passphrase or the path. A secret, so withheld.
    #[withheld]
    Key(Key),
    /// Open the flow: My seed makes my wallet, or its Check a multisig setup form; `on_keys` when
    /// the words are typed on an on-screen keyboard.
    Begin {
        for_check: bool,
        on_keys: bool,
    },
    /// Open the flow on the words of a Files file (`None` when the file holds no BIP-39 seed).
    #[withheld]
    OpenFile {
        words: Option<SecretText>,
        on_keys: bool,
    },
    /// A SeedQR's words, scanned, with the passphrase of the sheet that asked.
    #[withheld]
    Scanned {
        words: SecretText,
        passphrase: SecretText,
    },
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// Ask for a scan.
    Scan(ScanFor),
    /// Done, Cancel: the flow is over and its page is left.
    Leave,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The ways in to the key: the word grid. The other forms are not built.
    Ways(ways::Press),
    /// Type the words.
    Type,
    /// Scan a SeedQR.
    Scan,
    /// A word the keyed grid offers, by its place in the strip.
    Candidate(u8),
    /// The words typed are taken.
    Words,
    /// Passphrase card: no passphrase.
    NoPass,
    /// Passphrase card: add one.
    AddPass,
    /// A press on the passphrase fields.
    Pass(pass::Press),
    /// Use the passphrase typed.
    UsePass,
    /// Account card: one of the five accounts.
    Pick(Account),
    /// Account card: another path.
    Other,
    /// The path field takes the keys.
    PathField,
    /// The script of another path, by its place in the list.
    Script(u8),
    /// Use the path typed.
    UsePath,
    /// The xpub plain, or in its SLIP-132 spelling.
    Spelling(bool),
    /// Result card: the code of the xpub (0) or of the first receive address (1).
    Qr(u8),
    /// Result card: another account of the same seed.
    Another,
    /// Result card: another seed.
    AnotherSeed,
    /// A card's header: go back to it, dropping the later cards.
    Step(u8),
    /// A card's header: open it.
    Show(u8),
    /// Done.
    Done,
    /// Cancel.
    Cancel,
}
