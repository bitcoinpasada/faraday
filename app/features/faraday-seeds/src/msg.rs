use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::Confirm;
use faraday_kernel::{FileId, Gate, KeyId, Message, Public, ScanFor, WalletId};
use faraday_keys::kef::Envelope;
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::read::{ForSpendBackup, Opening, Source};
use crate::shape::Focus;
use crate::state::Taken;

/// What a job of the sheet works out.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// The key the two fields make, for the sheet to show.
    With,
    /// The key a choice loads: Plain, or with the passphrase.
    Choose {
        /// Whether the choice loads the key with the passphrase.
        with_pass: bool,
    },
}

/// Where a code the camera read came from.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Scanned {
    /// The Sweep sheet's own scanner.
    Sweep,
    /// Home's Scan, or a read card's Sweep way: a private key opens the Sweep sheet on it, and a
    /// seed (its words, a SeedQR, a CompactSeedQR) the seed sheet.
    Home,
    /// Scan its xpub on this key slot (from 0) of Make a new wallet: a seed opens the seed sheet,
    /// and the key it loads goes to that slot ([`Out::Slotted`]).
    Slot(u8),
    /// Add a key's own Scan: a seed opens the seed sheet, whose choice goes back to Add a key
    /// ([`Out::Entered`]).
    AddKey,
    /// The key scanner of a loaded wallet short of a key: a seed that is one of its missing keys
    /// loads at once, and any other opens the seed sheet for a passphrase that makes it one.
    Wallet(WalletId),
    /// Any other scanner: a private key there is refused.
    Other,
}

/// What the key store answered to a key added by the sheet.
#[derive(Public, PartialEq)]
pub enum Added {
    /// The key was added.
    Key(KeyId),
    /// The key is already here: taken as the existing key.
    Duplicate,
    /// The key store refused.
    Refused(Taken),
}

/// What the session answered to the key a loaded key's words and a typed passphrase make, added
/// beside the loaded one, or to the key Home's Scan read, added for Use.
#[derive(Public, PartialEq)]
pub enum Passphrased {
    /// The key is held: its fingerprint.
    Key(Fingerprint),
    /// The key store refused.
    Refused(Taken),
}

/// What the session answered to the wallet the typed seeds make.
pub enum Made {
    /// The wallet was made.
    Wallet(WalletId),
    /// A wallet of several keys comes in only through the sheet that shows its keys.
    Unconfirmed(Box<Confirm>),
    /// The key store refused.
    Refused(Taken),
}

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the sheet's controls.
    Press(Press),
    /// A key typed: a character of a passphrase, of the private key or of a box. A secret, so
    /// withheld.
    #[withheld]
    Key(Key),
    /// A seed was read: the sheet asks how it loads.
    #[withheld]
    Open(Opening),
    /// A passphrase opened Krux code carries to the next seed's fields.
    #[withheld]
    Carry(SecretText),
    /// A scan read something that is no seed and no Krux code: a passphrase carried is
    /// forgotten, so it fills no later, unrelated seed's fields (`main` e867840c5).
    Forget,
    /// A private key read by Home's Scan or a read card: the Sweep sheet opens on it.
    #[withheld]
    SweepKey(SecretText),
    /// A seed Spend from a backup's intake scanner read: the sheet asks how it loads and adds it.
    /// With a described wallet open, one of its missing keys loads at once, and a seed that is none
    /// of them asks for the passphrase that makes it one.
    #[withheld]
    SpendSeed(Option<WalletId>, Bytes),
    /// As [`Msg::SpendSeed`], for the seed a Krux code that scanner read held.
    #[withheld]
    SpendOpened(Option<WalletId>, Opening),
    /// Files' Spend from backup on this file of seed words: the seed is loaded as it stands, with no
    /// passphrase, and the tab is told.
    SpendWords(FileId),
    /// The session's answer to that file's bytes asked for.
    #[withheld]
    SpendWordsRead(Option<Bytes>),
    /// The session's answer to the file's seed added: its fingerprint, and why it was not taken.
    #[withheld]
    SpendWordsAdded(Fingerprint, Result<(), Box<faraday_keys::Refusal>>),
    /// A code the camera read, for the Sweep sheet's scanner, or Home's Scan's seed or private
    /// key.
    #[withheld]
    Code(Scanned, Bytes),
    /// The seed a Krux code held, once its passphrase opened it, by where the code was read: as a
    /// seed read there.
    #[withheld]
    CodeOpened(Scanned, Opening),
    /// The Sweep sheet's own scanner closed.
    Back,
    /// The page the Sweep sheet is up over is left: the sheet goes off the screen, what it holds
    /// kept until a lock (A13).
    SweepLeft,
    /// That page is shown again: the sheet is up as it was.
    SweepBack,
    /// Typing in the sheet's passphrase fields has paused: the key the two make is worked out.
    Paused,
    /// A job's answer: its ticket, what it worked out and the key it gave.
    Worked {
        /// The ticket of the sheet's job.
        ticket: u32,
        /// The step the job worked out.
        step: Step,
        /// The fingerprint of the key it gave, if any.
        fp: Option<Fingerprint>,
    },
    /// The key store's answer to a key added for a wallet's missing key (the sheet's ticket, the
    /// wallet, the key's place in it).
    Added {
        /// The sheet's ticket.
        ticket: u32,
        /// The wallet the key was added for.
        wallet: WalletId,
        /// The key's place in the wallet.
        n: usize,
        /// What the key store answered.
        done: Added,
    },
    /// The session's answer to a wallet's missing key its key scanner read: the key's place in the
    /// wallet, from 0.
    WalletAdded {
        /// The wallet the key is of.
        wallet: WalletId,
        /// The key's place in the wallet.
        n: usize,
        /// What the key store answered.
        done: Added,
    },
    /// The session's answer to the key a loaded key's words and a passphrase make, added for Use
    /// loaded (the sheet's ticket, the loaded key it was made of); and to the key Home's Scan
    /// read, added from the sheet for Use (`plain` its key without a passphrase).
    Passphrased {
        /// The sheet's ticket.
        ticket: u32,
        /// The fingerprint of the loaded key the new key was made of.
        plain: Fingerprint,
        /// What the session answered.
        done: Passphrased,
    },
    /// The session's answer to the wallet the seeds make.
    #[withheld]
    Made(Made),
    /// A file put in the Outbox.
    Put(bool),
    /// A slider pressed, dragged or stepped to a value.
    Slide {
        /// The slider.
        id: u8,
        /// The value it is at.
        value: u8,
    },
    /// A timed run of the Krux read is out, or ended.
    Timing(bool),
    /// A timed run's answer, in milliseconds, none for a run that was stopped.
    Timed(Option<u64>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
    /// The sheet closed with nothing taken.
    Closed,
    /// Not this one: the words go and the intake scanner comes back.
    Skipped,
    /// The seed is none of a loaded key's: Add a key takes the words and the passphrase as typed.
    #[withheld]
    Typed {
        /// The seed words as typed.
        words: SecretText,
        /// The passphrase as typed.
        passphrase: SecretText,
    },
    /// As [`Out::Typed`], for a seed Add a key's own Scan read: Add a key keeps what it was begun
    /// for.
    #[withheld]
    Entered {
        /// The seed words as read.
        words: SecretText,
        /// The passphrase as typed.
        passphrase: SecretText,
    },
    /// It is a Seed XOR part: Add a key's form opens with these words in.
    #[withheld]
    Xor(SecretText),
    /// The code is also a Krux encrypted code: open it as one.
    #[withheld]
    Kef(Envelope),
    /// The choice for the screen that asked: the seed and its passphrase, and the key they make.
    #[withheld]
    Chosen(Chosen),
    /// A loaded key was taken into a slot of the flow (the seeds piece's slot).
    Took(Fingerprint),
    /// A seed loaded as a missing key of a wallet: the wallet, the key's place in it.
    WalletKey {
        /// The wallet the key loaded for.
        wallet: WalletId,
        /// The key's place in the wallet.
        n: usize,
        /// The key loaded.
        key: KeyId,
        /// Spend from a backup opened the sheet; else a wallet's key scanner read the seed.
        tab: bool,
        /// The loaded seed it was made from, where the sheet asked a stray seed's passphrase for
        /// Spend from a backup.
        stray: Option<Fingerprint>,
    },
    /// The key scanner of this wallet goes on: a spend from it still wants a key, and what it read
    /// was one of them, or none to load, with the note that says so.
    ScanOn(WalletId),
    /// The wallet the seeds make was made.
    Made(WalletId),
    /// A wallet of several keys waits for the sheet that shows its keys.
    #[withheld]
    Unconfirmed(Box<Confirm>),
    /// The sheet added the key Home's Scan read, or found it held: it is in the session, and the
    /// scan lands on its row (F356).
    Landed(Fingerprint),
    /// The sheet added the key a seed read on a slot's Scan of Make a new wallet makes, or found it
    /// held: the slot (from 0) it was read for and the key.
    Slotted(u8, Fingerprint),
    /// The seed Spend from a backup's intake scanner read is in the session.
    Came(Fingerprint),
    /// The seed of the words file Spend from a backup was opened on is in the session.
    CameFromFile(Fingerprint),
    /// That seed was not taken: why.
    NotLoaded(Box<faraday_keys::Refusal>),
    /// What Spend from a backup read, by its scanner or from a file, is no seed: no sheet opens.
    NotASeed,
    /// The Sweep sheet closed, its key erased.
    Swept,
}

/// What a choice on the sheet gives the screen that asked.
pub struct Chosen {
    /// The words, or the loaded key they are of.
    pub source: Source,
    /// The passphrase, empty for none.
    pub passphrase: SecretText,
    /// The key the words make with it.
    pub key: Fingerprint,
    /// The loaded key the words are of, when they are.
    pub loaded: Option<Fingerprint>,
    /// What the Spend tab opened the sheet for.
    pub spend: Option<ForSpendBackup>,
}

/// What a press on the piece's boxes and buttons sends (`main`'s `SeedsAction`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Piece {
    /// On to the wallet's shape: M of N, the kind, the path.
    Shape,
    /// Back to the seeds.
    Keys,
    /// The kind, by its place among the kinds of this many keys.
    Kind(u8),
    /// One account up or down.
    Account(bool),
    /// The kind's standard path.
    Standard,
    /// A path typed in.
    Custom,
    /// Typing goes to this box: a press in it.
    Focus(Focus),
    /// Typing goes to this box, opened by a button beside it, not pressed in.
    Open(Focus),
    /// Empty a cosigner's box.
    Clear(u8),
    /// A seed already loaded, by fingerprint.
    UseLoaded([u8; 4]),
    /// Ticks or unticks a loaded key among those to use.
    Tick([u8; 4]),
    /// Uses the ticked loaded keys, in the order ticked, as far as the slots and the passphrase
    /// question go.
    UseTicked,
    /// Make the wallet.
    Make,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Load the seed with no passphrase.
    Plain,
    /// Show the two passphrase fields.
    AddPass,
    /// A press on the passphrase's box or eye.
    Pass(pass::Press),
    /// A key typed in a passphrase field, from the route the runtime sends keys through (04
    /// §12.6.7): the fields are secret, so with a stick in the runtime sends none.
    PassKey(faraday_port::event::Typed),
    /// Load the seed with the passphrase typed twice.
    WithPass,
    /// It is a Seed XOR part.
    Xor,
    /// Not this one.
    Skip,
    /// The code is also a Krux encrypted code: open it as one.
    Kef,
    /// The sheet's Cancel.
    Cancel,
    /// The Tools tile: the Sweep sheet, with nothing read.
    SweepOpen,
    /// Typing goes to the private key's field.
    SweepField,
    /// A key typed in the private key's field, from the route the runtime sends keys through
    /// (04 §12.6.7): the field is secret, so with a stick in the runtime sends none.
    SweepKey(faraday_port::event::Typed),
    /// The key typed is read.
    SweepUse,
    /// The hold that signs.
    SweepHold,
    /// The sheet's Scan: its own scanner asks for a private key, or once the key is in, a PSBT.
    SweepScan,
    /// What was signed, as a QR code.
    SweepShowQr,
    /// The sheet closes and the key is erased.
    SweepDone,
    /// A press on the seeds piece.
    Piece(Piece),
}
