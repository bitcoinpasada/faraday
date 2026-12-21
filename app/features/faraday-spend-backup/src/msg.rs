use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{AddRefusal, SpendOpen};
use faraday_kernel::{
    Ending, FileId, FlowMsg, Gate, KeyId, Message, Public, SampleAsk, ScanFor, Ticket, WalletId,
};
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::{Form, GuessWay, Step};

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
    /// Spend from this wallet, on its card or in the list of what is loaded: begins on it, once
    /// the spend open of another wallet is given up.
    SpendFrom(WalletId),
    /// The walk-through from its first page, with something loaded already.
    Walkthrough,
    /// This loaded seed opens as a single-key wallet.
    SeedWallet(Fingerprint),
    /// The wallet's own page: its keys here cannot sign yet.
    OpenWallet(WalletId),
    /// Restore a wallet, for a key no loaded wallet uses.
    Restore,
    /// The spend open on Spend's page goes on there.
    CarryOn,
    /// The tab's page is on screen now.
    Shown,
    /// Scan the QR codes you have: the intake scanner.
    Scan,
    /// Scan the descriptor: the intake scanner, titled for it.
    ScanDescription,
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
    /// A press on the form that shapes the seeds' wallet by hand.
    Shape(Form),
    /// A key or a press on the form's field.
    Field(faraday_text_field::Msg),
    /// The scanner read a cosigner's account key for the form.
    KeyScanned(Text),
    /// The session's answer to a key file's bytes asked for.
    #[withheld]
    KeyRead {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The file's bytes.
        got: Option<Bytes>,
    },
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
    /// The spend open on Spend's page changed, or there is none now. The tab follows only the
    /// spend it began, and asks before it gives up any.
    Spending(Option<SpendOpen>),
    /// A code the intake scanner read that is kept in Files: a PSBT, or a wallet's description or
    /// split sheet.
    #[withheld]
    Scanned {
        /// It is a PSBT.
        psbt: bool,
        /// The code's bytes.
        code: Bytes,
    },
    /// The session filed it, or refused the file.
    Filed(Option<FileId>),
    /// The session's answer to the description's bytes asked for: none where the file is gone.
    #[withheld]
    Read {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The file's bytes.
        got: Option<Bytes>,
    },
    /// The session's answer to a split sheet's bytes asked for.
    #[withheld]
    SheetRead {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The sheet's file.
        file: FileId,
        /// The file's bytes.
        got: Option<Bytes>,
    },
    /// Files' Spend from backup on this wallet file: the tab starts on it.
    TakeFile(FileId),
    /// Files' Spend from backup on a file of seed words, whose seed is on its way: What do you
    /// have? shows.
    TakeWords,
    /// The wallet made again from the seeds alone, as this way of the guess; a guess of one key
    /// says which: the fingerprint of the seed it began from.
    Remake(GuessWay, Option<Fingerprint>),
    /// The session's answer to the wallet added.
    Added {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The wallet added, or why it was refused.
        done: Result<WalletId, Box<AddRefusal>>,
    },
    /// The wallet confirmation sheet's hold: the wallet of several keys is added.
    Confirm,
    /// The account sheet's choice of an export's account.
    Which(faraday_present::account::Account),
    /// Either sheet's Cancel: the wallet is not added.
    Decline,
    /// The session's answer to the wallet confirmed on the sheet.
    Confirmed {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The wallet added, or why it was refused.
        done: Result<WalletId, faraday_keys::Refusal>,
    },
    /// A seed asked for here is in the session: the one typed on Add a key, or the one read by
    /// the intake scanner (`scanned`), after which the camera comes back while more is needed.
    Came {
        /// The key's fingerprint.
        seed: Fingerprint,
        /// The intake scanner read it.
        scanned: bool,
    },
    /// The seeds sheet loaded a key of the described wallet.
    CameAs {
        /// The key loaded.
        key: KeyId,
        /// The stray seed it was made from with a passphrase, whose place it takes.
        from: Option<Fingerprint>,
    },
    /// What the intake scanner read is no seed.
    NotASeed,
    /// The seed of a words file was not taken: the key store's refusal.
    NotLoaded(Box<faraday_keys::Refusal>),
    /// The intake scanner read a part of a key while keys may not load.
    KeysWait,
    /// The session marked the wallet checked, or no longer holds it.
    Marked,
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
    /// Unlock the vault of this file of Files, and come back here.
    Unlock(FileId),
    /// Load from the open vault of this file of Files.
    LoadFrom(FileId),
    /// Copy files in from a stick.
    Stick,
    /// Lock, before a stick goes in.
    Lock,
    /// Show the chosen wallet as a QR code.
    ShowWallet,
    /// Forget the route and the pages closed, and start again: asks first with a begun spend open.
    StartOver,
    /// The question's yes: start again, and the open spend goes.
    StartOverSure,
    /// The question's Keep going: nothing changes.
    StartOverNot,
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
    /// Sign the PSBT in this file of Files.
    UsePsbt(FileId),
    /// The vault of this file of Files, by its name: its Unlock, coming back here, or the Load
    /// sheet of it open, over this page.
    Vault(FileId, Text, faraday_kernel::feature::VaultAsk),
    /// Show the wallet as a QR code.
    ShowWallet(WalletId),
    /// The spend open on Spend's page is given up.
    GiveUp,
    /// The spend open goes on, on Spend's page.
    CarryOn,
    /// This wallet's own page.
    OpenWallet(WalletId),
    /// Restore a wallet.
    Restore,
    /// After a lock that found the tab on screen: its page shows again.
    Open,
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
    /// Scan the descriptor, where the question asks for it.
    ScanDescription,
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
    /// A press on the form that shapes the wallet.
    Shape(Form),
    /// A key typed while the form's field is focused, by the route from the root.
    FieldKey(faraday_port::event::Typed),
    /// A press on the form's field.
    FieldAt(faraday_text_field::Press),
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
    /// Spend from this loaded wallet, whose keys here can sign.
    SpendFrom(WalletId),
    /// Show this loaded wallet's page: its keys here cannot sign yet.
    OpenWallet(WalletId),
    /// Walk through from the start, with something loaded.
    Walkthrough,
    /// Spend from this loaded seed as a single-key wallet.
    SeedWallet(Fingerprint),
    /// Restore the wallet of a loaded key.
    Restore,
    /// Go on with the spend open.
    CarryOn,
    /// Open the wallet in this file of Files.
    UseFile(FileId),
    /// Rebuild the wallet from the split sheets in Files.
    Rebuild,
    /// Sign the PSBT in this file of Files.
    UsePsbt(FileId),
    /// Unlock the vault of this file of Files, and come back here.
    Unlock(FileId),
    /// Load from the open vault of this file of Files.
    LoadFrom(FileId),
    /// Ask for the stick.
    Stick,
    /// Ask for a lock.
    Lock,
    /// Show the wallet as a QR code.
    ShowWallet,
    /// Returns the flow to its first step, dropping what was entered.
    StartOver,
    /// Start over, on the question a begun spend has it ask.
    StartOverSure,
    /// Keep going, on the same question.
    StartOverNot,
    /// Open the sample spend.
    Sample,
    /// The wallet confirmation sheet's hold.
    Confirm,
    /// The account sheet's choice of an export's account.
    Which(faraday_present::account::Account),
    /// The wallet confirmation sheet's Cancel, or the account sheet's.
    Decline,
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Scan => Own::Scan,
            Press::ScanDescription => Own::ScanDescription,
            Press::ScanPsbt => Own::ScanPsbt,
            Press::PowerOff => Own::PowerOff,
            Press::TypeWords => Own::TypeWords,
            Press::Unsure => Own::Unsure,
            Press::Everything => Own::Everything,
            Press::NoDescription => Own::NoDescription,
            Press::Shape(press) => Own::Shape(press),
            Press::FieldKey(t) => Own::Field(faraday_text_field::Msg::Key(t.key)),
            Press::FieldAt(p) => Own::Field(faraday_text_field::Msg::Press(p)),
            Press::StrayPass(fp) => Own::StrayPass(fp),
            Press::NoMoney => Own::NoMoney,
            Press::Passphrase(yes) => Own::Passphrase(yes),
            Press::Again(scan) => Own::Again(scan),
            Press::More(bit) => Own::More(bit),
            Press::MoreAddresses => Own::MoreAddresses,
            Press::Choose(id) => Own::Choose(id),
            Press::SpendFrom(id) => Own::SpendFrom(id),
            Press::OpenWallet(id) => Own::OpenWallet(id),
            Press::Walkthrough => Own::Walkthrough,
            Press::SeedWallet(key) => Own::SeedWallet(key),
            Press::Restore => Own::Restore,
            Press::CarryOn => Own::CarryOn,
            Press::UseFile(file) => Own::UseFile(file),
            Press::Rebuild => Own::Rebuild,
            Press::UsePsbt(file) => Own::UsePsbt(file),
            Press::Unlock(file) => Own::Unlock(file),
            Press::LoadFrom(file) => Own::LoadFrom(file),
            Press::Stick => Own::Stick,
            Press::Lock => Own::Lock,
            Press::ShowWallet => Own::ShowWallet,
            Press::StartOver => Own::StartOver,
            Press::StartOverSure => Own::StartOverSure,
            Press::StartOverNot => Own::StartOverNot,
            Press::Sample => Own::Sample,
            Press::Confirm => Own::Confirm,
            Press::Which(account) => Own::Which(account),
            Press::Decline => Own::Decline,
        }
    }
}
