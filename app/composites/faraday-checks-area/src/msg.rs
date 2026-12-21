use faraday_kernel::{Ending, Message, ScanFor, Tool};
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::Page;

#[derive(Message)]
/// A message the checks composite takes.
pub enum Msg {
    /// Withheld: the seed checks' own message carries typed keys, words and a passphrase.
    #[withheld]
    SeedChecks(faraday_seed_checks::Msg),
    /// A press on a page of the area.
    Press(Press),
    /// The seed checks asked for a scan: the answer comes back to them.
    SeedAsked(ScanFor),
    /// The camera's answer to the scan in flight.
    #[withheld]
    Scanned(SecretText),
    /// The camera's answer where the code is no text (a CompactSeedQR).
    #[withheld]
    ScannedCode(Bytes),
    /// The seed the Krux code opened for the Seed card held, in words.
    #[withheld]
    SeedOpened(faraday_text::secret::SecretText),
    /// A share or a codex32 string the Seed card's Krux code held: the card takes it as its
    /// scanner takes one. Withheld: it is a part of a seed.
    #[withheld]
    SeedPartOpened(faraday_text::secret::SecretText),
    /// The scan the seed checks asked ended with Type the words instead: they choose that way.
    TypeWords,
    /// A page of the area was left (A13): the seed checks drop what they held.
    Left,
}

impl Msg {
    /// The seed checks' flow opened afresh, which opens its page: My seed makes my wallet's, or
    /// with `for_check` Check a multisig setup's.
    #[must_use]
    pub fn begin(for_check: bool) -> Msg {
        Msg::SeedChecks(faraday_seed_checks::Msg::Own(
            faraday_seed_checks::Own::Begin {
                for_check,
                on_keys: false,
            },
        ))
    }

    /// Files' Check a backup: My seed makes my wallet opens on the file of seed words or one share.
    #[must_use]
    pub fn backup_file(id: faraday_kernel::FileId) -> Msg {
        Msg::SeedChecks(faraday_seed_checks::Msg::Own(
            faraday_seed_checks::Own::File(id),
        ))
    }

    /// A file of Files taken as the setup on Check a multisig setup's Setup card, as a press on
    /// the file's row there does (Files' Check this setup, after [`Msg::begin`]).
    #[must_use]
    pub fn setup_file(id: faraday_kernel::FileId) -> Msg {
        Msg::SeedChecks(faraday_seed_checks::Msg::Own(
            faraday_seed_checks::Press::SetupFile(id).into(),
        ))
    }
}

impl From<Press> for Msg {
    /// A press of a child's page reaches its child.
    fn from(press: Press) -> Msg {
        match press {
            Press::SeedChecks(p) => Msg::SeedChecks(p.into()),
            Press::Check(_)
            | Press::Session(_)
            | Press::Backup
            | Press::Ways(_)
            | Press::Cancel => Msg::Press(press),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    /// **Open Files** of a tool with nothing to work on: the page of Files is shown.
    Files,
    /// **Bring in from** the stick that is in: its visit, from the page shown.
    Visit,
    /// Open a page of the area.
    Open(Page),
    /// The composite was left with this ending.
    Leave(Ending),
    /// Ask for a scan for this purpose.
    Scan(ScanFor),
    /// Open a Krux code for the Seed card; its seed comes back as [`Msg::SeedOpened`]. Withheld:
    /// the code is a secret's.
    #[withheld]
    Krux(faraday_kernel::KruxFrom),
    /// Go to this tool.
    Go(Tool),
    /// Add a key on the form of this code, which reads a backup in that form back.
    AddKey(u8),
    /// Open this wallet's page: Check a multisig setup's Open the wallet.
    OpenWallet(faraday_kernel::WalletId),
    /// A public value to show as a code on the QR sheet: what it is, and its text.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// A key of a loaded wallet ticked on Check a multisig setup's Result: the wallet's own tick.
    TickKey {
        /// The wallet loaded.
        wallet: faraday_kernel::WalletId,
        /// The key's place among the wallet's keys.
        key: u8,
    },
    /// A published sample a page asked for.
    Sample(faraday_kernel::SampleAsk),
    /// The keys the person ticked on Check a multisig setup's Result, for the wallet added from
    /// it: the wallets' key checks take them.
    Ticked {
        /// The wallet added.
        wallet: faraday_kernel::WalletId,
        /// The policy the Result showed.
        from: Box<faraday_bip::policy::WalletPolicy>,
        /// One flag per key of `from`: whether the person ticked it.
        ticks: Vec<bool>,
    },
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A row that opens a tool.
    Check(Tool),
    /// A row of the session pane, which the frame filled in: the session answers none, and so
    /// does the page.
    Session(faraday_present::SessionPress),
    /// The Check a backup row: opens the menu of forms.
    Backup,
    /// A way of the backup menu: a form, which opens its tool, or Other forms, which opens or
    /// closes its rows.
    Ways(faraday_ways_in::Press),
    /// The menu's Cancel, and a press beside it.
    Cancel,
    /// A press on the seed checks' page.
    SeedChecks(faraday_present::PressOf<faraday_seed_checks::SeedChecks>),
}
