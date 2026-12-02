use faraday_bip::keys::Fingerprint;
use faraday_kernel::{
    Ending, FileId, FlowMsg, Gate, Message, Public, SampleAsk, ScanFor, WalletId,
};
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::{GuessWay, Step};

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// Begin Spend from a backup (03 §6.1).
    Begin {
        /// The wallet to spend from.
        from: WalletId,
    },
    /// Scan the QR codes you have: the intake scanner.
    Scan,
    /// Scan the PSBT.
    ScanPsbt,
    /// Power off.
    PowerOff,
    /// Type the words.
    TypeWords,
    /// Not sure what you have?: the list of what each thing looks like.
    Unsure,
    /// That's everything: one seed opens as a single-key wallet.
    Everything,
    /// I can't find one: the seeds' wallet is shaped by hand.
    NoDescription,
    /// Add its passphrase, for a seed that is none of the described wallet's keys.
    StrayPass(Fingerprint),
    /// No money shows: the next kind of wallet the seeds may be.
    NoMoney,
    /// The passphrase question's answer: yes, type it, or no.
    Passphrase(bool),
    /// After every kind: back to What do you have?, with the camera (`true`) or a passphrase.
    Again(bool),
    /// The passphrase typed on the sheet the question or Again opened, for the loaded seed
    /// `plain`: moved in, sent on to the session and kept nowhere here.
    #[withheld]
    Typed {
        /// The loaded seed the passphrase is for.
        plain: Fingerprint,
        /// The passphrase typed.
        passphrase: SecretText,
        /// Why the passphrase was asked.
        why: Why,
    },
    /// The session's answer: the key the seed and the passphrase made, none if the key store
    /// refused it.
    Made {
        /// The loaded seed the key was made from.
        plain: Fingerprint,
        /// Why the passphrase was asked.
        why: Why,
        /// The fingerprint of the key made, if the key store took it.
        made: Option<Fingerprint>,
    },
    /// A card's More about this, by its bit.
    More(u8),
    /// Five more addresses on each chain.
    MoreAddresses,
    /// Spend from this wallet of the session.
    Choose(WalletId),
    /// Open the wallet in this file of Files.
    UseFile(FileId),
    /// Rebuild the wallet from the split sheets in Files.
    Rebuild,
    /// Sign the PSBT in this file of Files.
    UsePsbt(FileId),
    /// Copy files in from a stick.
    Stick,
    /// Lock, before a stick goes in.
    Lock,
    /// Show the chosen wallet as a QR code.
    ShowWallet,
    /// Forget the route and the pages closed, and start again.
    StartOver,
    /// Load the published sample PSBT (Faraday Demo's).
    Sample,
}

/// What a passphrase typed for a loaded seed is for.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Why {
    /// Check the money's passphrase question: the guess goes on with the key it makes.
    Guess,
    /// Typed after every kind was tried: the seed is its key with the passphrase from now on.
    Replace,
}

/// What the flow asks of the rest of the app, as typed asks (the composite wires them).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Type the words into the key store: Add a key, on its words.
    TypeWords,
    /// Add its passphrase, for the seed with this fingerprint.
    Passphrase(Fingerprint),
    /// A passphrase for the seed the guess is made from, and a word asked for.
    GuessPassphrase,
    /// A passphrase that makes the seed with this fingerprint its key with it, after every kind
    /// was tried.
    ReplacePassphrase(Fingerprint),
    /// Copy files in from a stick.
    Stick,
    /// Lock.
    Lock,
    /// Power off.
    PowerOff,
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// A press that would show a secret.
    Reveal(Gate),
    /// Load a published sample.
    Sample(SampleAsk),
    /// Ask for a scan: the keys, a description or a PSBT.
    Scan(ScanFor),
    /// Ask the key store, Add a key or the lock for what the press names.
    Ask(Ask),
    /// Open the wallet in this file of Files.
    UseFile(FileId),
    /// Rebuild the wallet from the split sheets in Files.
    Rebuild,
    /// Sign the PSBT in this file of Files.
    UsePsbt(FileId),
    /// Make the wallet again as this way of the guess, from the seeds; a guess of one key says
    /// which: the fingerprint of the seed it began from.
    Remake(GuessWay, Option<Fingerprint>),
    /// The wallet is checked this power-on: "Yes, my money shows".
    Checked(WalletId),
    /// Show the wallet as a QR code.
    ShowWallet(WalletId),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Scan the QR codes you have.
    Scan,
    /// Opens the scan of the PSBT to spend.
    ScanPsbt,
    /// Powers the computer off.
    PowerOff,
    /// Switches from scanning to typing the backup's words.
    TypeWords,
    /// Show the list of what each thing looks like.
    Unsure,
    /// One seed is everything: it opens as a single-key wallet.
    Everything,
    /// No description can be found: the wallet is shaped by hand.
    NoDescription,
    /// Add a passphrase to this seed.
    StrayPass(Fingerprint),
    /// No money shows: try the next kind of wallet.
    NoMoney,
    /// Answer the passphrase question: yes or no.
    Passphrase(bool),
    /// Go back to What do you have?, with the camera or a passphrase.
    Again(bool),
    /// Open a card's More about this, by its bit.
    More(u8),
    /// Show five more addresses on each chain.
    MoreAddresses,
    /// Choose the wallet to spend from.
    Choose(WalletId),
    /// Open the wallet in this file of Files.
    UseFile(FileId),
    /// Rebuild the wallet from the split sheets in Files.
    Rebuild,
    /// Sign the PSBT in this file of Files.
    UsePsbt(FileId),
    /// Ask for the stick.
    Stick,
    /// Ask for a lock.
    Lock,
    /// Show the wallet as a QR code.
    ShowWallet,
    /// Returns the flow to its first step, dropping what was entered.
    StartOver,
    /// Open the sample spend.
    Sample,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Scan => Own::Scan,
            Press::ScanPsbt => Own::ScanPsbt,
            Press::PowerOff => Own::PowerOff,
            Press::TypeWords => Own::TypeWords,
            Press::Unsure => Own::Unsure,
            Press::Everything => Own::Everything,
            Press::NoDescription => Own::NoDescription,
            Press::StrayPass(fp) => Own::StrayPass(fp),
            Press::NoMoney => Own::NoMoney,
            Press::Passphrase(yes) => Own::Passphrase(yes),
            Press::Again(scan) => Own::Again(scan),
            Press::More(bit) => Own::More(bit),
            Press::MoreAddresses => Own::MoreAddresses,
            Press::Choose(id) => Own::Choose(id),
            Press::UseFile(file) => Own::UseFile(file),
            Press::Rebuild => Own::Rebuild,
            Press::UsePsbt(file) => Own::UsePsbt(file),
            Press::Stick => Own::Stick,
            Press::Lock => Own::Lock,
            Press::ShowWallet => Own::ShowWallet,
            Press::StartOver => Own::StartOver,
            Press::Sample => Own::Sample,
        }
    }
}
