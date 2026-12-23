use faraday_kernel::session::{AddRefusal, Comparison, NotKept};
use faraday_kernel::{Ending, FileId, FlowMsg, KeyId, Message, ScanFor, Ticket, WalletId};
use faraday_keys::Refusal as KeysRefusal;
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::event::Typed;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;
use faraday_ways_in as ways;

use crate::account::Account;
use crate::{Page, Step};

/// What the feature's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The page's typed fields, each with its own route for the keys typed in it (04 §12.6.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The words typed.
    Words,
    /// The share, string or part typed.
    Line,
    /// The passphrase pair: the box `pass_field` has focused, which a press on a box moves.
    Pass,
    /// The path typed.
    Path,
    /// The value typed to compare with the Result.
    Compare,
}

/// The flow's own messages: presses on a card, typed keys, and how the flow is opened and
/// answered.
#[derive(Message)]
pub enum Own {
    /// A press on one of the card's controls.
    Press(Press),
    /// A key typed in one of the page's fields: a word, a passphrase or the path. A secret, so
    /// withheld.
    #[withheld]
    Key(Field, Typed),
    /// Open the flow: My seed makes my wallet, or its Check a multisig setup form.
    Begin {
        /// Whether the flow opens on the multisig setup form.
        for_check: bool,
    },
    /// Open the flow on the words of a Files file (`None` when the file holds no BIP-39 seed).
    #[withheld]
    OpenFile {
        /// The words of the file, if it holds a seed.
        words: Option<SecretText>,
    },
    /// Files' Check a backup, on a file of seed words or one share: its bytes are asked for, and
    /// the flow opens on them.
    File(FileId),
    /// The session's answer to that ask, under its ticket: none where the file went.
    #[withheld]
    FileRead {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The file's bytes, none where the file went.
        got: Option<Bytes>,
    },
    /// The scan of a seed ended with Type the words instead: the card goes on to its words,
    /// typed, as the words way does.
    TypeWords,
    /// What the scanner read, as text: a seed's words, a SLIP-39 share, a codex32 string; a setup
    /// or a value to compare where the Setup card or the compare asked.
    #[withheld]
    Scanned(SecretText),
    /// What the scanner read where it is no text: a CompactSeedQR's bytes.
    #[withheld]
    ScannedCode(Bytes),
    /// The seed the Krux code this flow asked to open held, in words.
    #[withheld]
    Opened(SecretText),
    /// A share or a codex32 string the Krux code this flow asked to open held: taken as the
    /// card's scanner takes one.
    #[withheld]
    OpenedPart(SecretText),
    /// The session's answer to Keep this key, with the ticket of the change that asked. It holds
    /// the check where the key was not kept, so it is withheld.
    #[withheld]
    Kept {
        /// The ticket of the change that asked.
        ticket: Ticket,
        /// The key kept, or why it was not.
        done: Result<KeyId, NotKept>,
    },
    /// The session's answer to Compare, with the ticket of the change that asked. It holds the
    /// check moved in whole, so it is withheld.
    #[withheld]
    Compared {
        /// The ticket of the change that asked.
        ticket: Ticket,
        /// What the comparison found, and the check given back.
        done: Comparison,
    },
    /// The session's answer to the file From Files asked for, with the ticket of the ask. The
    /// bytes are the file's, so it is withheld.
    #[withheld]
    CompareTaken(Ticket, Result<Bytes, KeysRefusal>),
    /// The session's answer to the file the Setup card's pick asked for, with the ticket of the
    /// ask. The bytes are the file's, so it is withheld.
    #[withheld]
    SetupTaken(Ticket, Result<Bytes, KeysRefusal>),
    /// The session's answer to Check a multisig setup's Add this wallet, with its ticket: added,
    /// or held back for its confirmation sheet, or refused.
    WalletAdded {
        /// The add's ticket.
        ticket: Ticket,
        /// Added, held back for its sheet, or refused.
        done: Result<WalletId, Box<AddRefusal>>,
    },
    /// The session's answer to the sheet's hold, with its ticket.
    WalletConfirmed {
        /// The hold's ticket.
        ticket: Ticket,
        /// Added, or refused.
        done: Result<WalletId, KeysRefusal>,
    },
}

impl From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            // A typed key can be a secret: it becomes the withheld message.
            Press::Key(field, typed) => Own::Key(field, typed),
            press => Own::Press(press),
        }
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// Ask for a scan.
    Scan(ScanFor),
    /// Open a Krux code for the Seed card: its sheet asks the passphrase over this page, and the
    /// seed it holds comes back as [`Own::Opened`]. Withheld: the code is a secret's.
    #[withheld]
    Krux(faraday_kernel::KruxFrom),
    /// **Open Files**: the page of Files is shown.
    Files,
    /// **Bring in from** the stick that is in: its visit, from this page.
    Stick,
    /// The flow is over (Done, Cancel or Back from the Seed card) and its page is left.
    Leave(Ending),
    /// Check a multisig setup's Open the wallet: the flow is over and this wallet's page opens.
    OpenWallet(WalletId),
    /// A public value to show as a code on the QR sheet: what it is, and its text (Check a
    /// multisig setup's first receive address).
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// A key of a loaded wallet ticked or unticked on the Result: the Wallets feature toggles the
    /// wallet's key at this place, as a press on its card does.
    TickKey {
        /// The wallet loaded.
        wallet: WalletId,
        /// The key's place among the wallet's keys.
        key: u8,
    },
    /// Practice's Use a sample: the sample setups are asked for, and come into the Inbox.
    Sample(faraday_kernel::SampleAsk),
    /// The keys the person ticked on the Result of the setup the wallet was added from: `from`
    /// is that setup's policy and `ticks` one flag per key of it. The wallets' key checks take
    /// them.
    Ticked {
        /// The wallet added.
        wallet: WalletId,
        /// The policy the Result showed.
        from: Box<faraday_bip::policy::WalletPolicy>,
        /// One flag per key of `from`: whether the person ticked it.
        ticks: Vec<bool>,
    },
}

impl From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The ways in: on the Seed card the words, which open the word grid, the forms typed one part
    /// at a time, and the scan of a SeedQR; on the Setup card the scan of a setup.
    Ways(ways::Press),
    /// The Krux code form's **Scan a Krux code**.
    KruxScan,
    /// The Krux code form's **From Files**, on this file.
    KruxFile(faraday_kernel::FileId),
    /// A word the keyed grid offers, by its place in the strip.
    Candidate(u8),
    /// A press on a cell of the grid, which places the caret: the characters of the words before
    /// it, or the place of the word of a keyed list to open again.
    WordsAt(usize),
    /// A key loaded here is the seed, as it is loaded.
    Loaded(KeyId),
    /// The words typed are taken.
    Words,
    /// The line typed goes in as one more share, string or part.
    Part,
    /// The parts in are put together.
    Parts,
    /// The codex32 string held at the index typed stays.
    KeepString,
    /// The codex32 string typed takes the place of the one held.
    ReplaceString,
    /// The correction of a codex32 string whose checksum fails (`docs/CODEX32.md` §8.4).
    Correct(faraday_ways_in::correct::Press),
    /// **Check a string** on the codex32 form, and its worksheet (`docs/CODEX32.md` §8.3).
    Check(faraday_ways_in::check::Press),
    /// The correction's re-entry pressed: its boxes have the keys.
    Retype,
    /// Passphrase card: no passphrase.
    NoPass,
    /// Passphrase card: add one.
    AddPass,
    /// A press on the passphrase fields.
    Pass(pass::Press),
    /// Use the passphrase typed.
    UsePass,
    /// Practice's **Use faraday**, from the host strip: the sample passphrase in the pair.
    UseFaraday,
    /// Account card: one of the five accounts.
    Pick(Account),
    /// Account card: another path.
    Other,
    /// The path field takes the keys.
    PathField,
    /// The words typed take the keys: a press on the grid focuses it.
    WordsField,
    /// A key typed in a field of this page, from the route the runtime sends keys through
    /// (04 §12.6.7): each field declares its own.
    Key(Field, Typed),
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
    /// Result card: keep the key in the session.
    Keep,
    /// Result card: Compare with the wallet app's, which opens the compare under the Result and
    /// closes it again.
    Compare,
    /// The compare's own Compare: the value in the field is compared.
    CompareGo,
    /// The compare's Scan: the value is scanned.
    CompareScan,
    /// The compare's From Files: the files that fit are offered as the step's pick, or no more.
    CompareFiles,
    /// A file of the step's pick: its text is compared.
    CompareFile(FileId),
    /// A press on the compare's field, which places its caret.
    CompareField(faraday_text_field::Press),
    /// Done.
    Done,
    /// Check a multisig setup's Check a seed against it: its Seed and Passphrase questions open.
    CheckSeed,
    /// Check a multisig setup's Another setup: the Setup card opens again, nothing kept.
    AnotherSetup,
    /// Check a multisig setup's Add this wallet: the wallet goes to the session, which holds it
    /// for its confirmation sheet.
    Add,
    /// Check a multisig setup's Open the wallet, once it is loaded here.
    OpenWallet,
    /// The confirmation sheet's hold: the wallet is added.
    Confirm,
    /// The confirmation sheet's Cancel, a press beside it and Escape: nothing is added.
    Decline,
    /// Check a multisig setup's Setup card: a file of Files read as a wallet, from the step's
    /// pick; its text is the setup.
    SetupFile(FileId),
    /// **Open Files**, where no setup waits.
    SetupFiles,
    /// **Bring in from** the stick that is in, where no setup waits.
    SetupStick,
    /// Check a multisig setup's Setup card: a wallet of several keys loaded here, from the step's
    /// pick, checked again by its own descriptor.
    SetupWallet(WalletId),
    /// Check a multisig setup's Result: the person's tick of key `n` (from 0), as compared with
    /// its own device; another press unticks it.
    Tick(u8),
    /// Check a multisig setup's Result: the first receive address as a code on the QR sheet.
    FirstCode,
    /// Practice's **Use a sample**, from the host strip: the next sample setup is taken as if
    /// scanned.
    Sample,
}
