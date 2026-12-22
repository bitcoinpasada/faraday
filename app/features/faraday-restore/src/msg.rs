use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::AddRefusal;
use faraday_kernel::session::Followed;
use faraday_kernel::{
    CodeOf, Ending, FileId, FlowMsg, Gate, Message, Public, ScanFor, Ticket, WalletId,
};
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;
use faraday_present::account::Account;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_ways_in::{Opening, Wants};

use crate::Step;
use crate::config::Unread;

/// What a flow's `update` takes: the runner's messages and the flow's own.
pub type Msg = FlowMsg<Step, Own>;

/// The flow's own messages (presses on a step's card, answers).
#[derive(Message)]
pub enum Own {
    /// A press on the Vault question, asked first (F351 point 11): the shared part's own.
    Vault(faraday_present::vault_first::VaultPress),
    /// A Kind row: its place among the kinds.
    Kind(u8),
    /// More kinds.
    MoreKinds,
    /// One more or one fewer signature needed.
    Signatures(Count),
    /// One more or one fewer key.
    Keys(Count),
    /// I have the seed, or I do not have it: the wallet comes from the seeds alone.
    Seeds,
    /// A way in over the open slot: a form to fill it on, or Other forms.
    Ways(faraday_ways_in::Press),
    /// Add a key's answer: a key came in for the slot, or was in already.
    Took(Fingerprint),
    /// A key the session holds, picked in Your choices for the open slot.
    Loaded(Fingerprint),
    /// The Account row's Change, or a step of its stepper.
    Account(Option<Count>),
    /// I have nothing to compare: Check answered as It matches my record is.
    NothingToCompare,
    /// The descriptor row: its code.
    Descriptor,
    /// A way on from Done.
    Then(Then),
    /// The session's answer to the wallet added.
    WalletAdded(Result<WalletId, Box<AddRefusal>>),
    /// The confirmation sheet's hold, Hold to add this wallet (F254): the session checks the
    /// wallet again and adds it.
    Confirm,
    /// The confirmation sheet's Cancel, and closing it: the wallet is not added.
    Decline,
    /// A press on key `n` (from 0) of the confirmation sheet: the person compared it with its own
    /// device, or takes that back (F286).
    Tick(u8),
    /// The session's answer to the wallet the person confirmed.
    Confirmed(Result<WalletId, faraday_keys::Refusal>),
    /// The session's answer to the wallet marked checked.
    Marked(Result<(), faraday_keys::Refusal>),
    /// Scan it: the wallet's description, scanned.
    Scan,
    /// Copy files in from the stick that is in.
    Stick,
    /// Lock, beside Copy files in.
    Lock,
    /// The scan's text: a description, or a piece of one.
    Scanned(SecretText),
    /// Files' Load the wallet: the flow begins again on the description the file holds.
    File(FileId),
    /// Files' Restore, on a file of seed words or one share: the flow stands on Seeds, what it
    /// has kept, and Add a key opens for the slot with the file.
    SeedFile(FileId),
    /// Files' Restore from the share files: each is read in turn as a piece of the description.
    Sheets(Vec<FileId>),
    /// The session's answer to one share file's bytes, under the ticket of the ask.
    #[withheld]
    SheetRead {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The file's bytes, none where the file is gone.
        got: Option<Bytes>,
    },
    /// The account sheet's choice: that account of the Coldcard export the file holds loads.
    Which(Account),
    /// The account sheet's Cancel (or its close): neither account loads.
    WhichNot,
    /// The session's answer to the silent payments wallet chosen, added as any wallet file's.
    SilentAdded(Result<WalletId, Box<AddRefusal>>),
    /// Home's Scan read a wallet description: the flow begins again on it, as on a file's.
    #[withheld]
    Described(SecretText),
    /// The session's answer to the file's bytes asked for, under the ticket of the ask: none
    /// where the file is gone. Withheld: a wallet file may hold private keys.
    #[withheld]
    FileRead {
        /// The ticket of the ask that this answers.
        ticket: Ticket,
        /// The file's bytes, none where the file is gone.
        got: Option<Bytes>,
    },
    /// The session's answer to `Follow` for a whole description of another network: what
    /// the move would carry of it.
    Followed(crate::follow::Kept, Result<Followed, faraday_keys::Refusal>),
    /// Not here: the first empty slot of a description is filled without its seed.
    NotHere,
    /// A slot marked Not here, pressed: it is empty again.
    Reopen(u8),
    /// Its xpub: the open slot of a multisig with no description takes a cosigner's key, scanned.
    ItsXpub,
    /// The Custom path row's Change: the field opens, filled with the path the keys are at.
    CustomPath,
    /// The Custom path row's Clear: the kind's standard path and the account again.
    ClearPath,
    /// Its xpub, typed: the field opens for a cosigner's key.
    TypeXpub,
    /// The button under the field: what is typed is taken, as Enter takes it.
    UseTyped,
    /// A key or a press on Keys' field.
    Field(faraday_text_field::Msg),
}

/// Where Done goes on to with the wallet restored.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Then {
    /// Back up this wallet.
    BackUp,
    /// Another wallet from these seeds: Make a new wallet, filled from this one.
    Another,
    /// Wallets, on the wallet's page.
    Wallets,
}

/// A count stepped up or down.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Count {
    /// One fewer.
    Fewer,
    /// One more.
    More,
}

/// What Restore asks Add a key for: the open slot's key, which Add a key checks against what the
/// slots want before anything loads.
#[derive(Public, PartialEq, Eq)]
pub struct Slot {
    /// Which opener draws the ways in.
    pub opening: Opening,
    /// The form to begin on, by its code, where one was pressed; the words otherwise.
    pub form: Option<u8>,
    /// What the slots take.
    pub wants: Wants,
    /// The file of Files the slot's seed, or a share of it, is in.
    pub file: Option<FileId>,
}

/// What the flow tells its parent.
#[derive(Message)]
pub enum Out {
    /// The flow ended.
    Leave(Ending),
    /// Show the flow's page: a build after a move takes in again the description it carried.
    Open,
    /// Open a vault on a stick, from the Vault question with nothing loaded: the parent shows
    /// Vaults, and Back there comes back to the question.
    Vaults,
    /// Ask for a scan.
    Scan(ScanFor),
    /// **Copy files in** from the stick that is in: its visit, from this page.
    Stick,
    /// **Lock**, where something held keeps the stick's files out: the lock asks first.
    Lock,
    /// A press that would show a secret.
    Reveal(Gate),
    /// Open Add a key for the open slot.
    Slot(Slot),
    /// A public value to show as a code: the wallet's descriptor.
    Code(CodeOf, Text),
    /// The wallet the confirmation sheet's hold added, with the keys the person ticked there: its
    /// key checks (F286).
    Ticked {
        /// The wallet added.
        wallet: WalletId,
        /// The wallet the sheet listed.
        from: Box<faraday_bip::policy::WalletPolicy>,
        /// One flag per key of `from`.
        ticks: Vec<bool>,
    },
    /// Back up begins on the wallet restored.
    BackUp(WalletId),
    /// Make a new wallet begins from the wallet restored, at its next account.
    Another(WalletId),
    /// The wallet's page on Wallets.
    Wallet(WalletId),
}

impl core::convert::From<Ending> for Out {
    fn from(ending: Ending) -> Out {
        Out::Leave(ending)
    }
}

/// What a press on one of the flow's own controls sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the Vault question, asked first (F351 point 11): the shared part's own.
    Vault(faraday_present::vault_first::VaultPress),
    /// A key the session holds, picked for the open slot.
    Loaded(Fingerprint),
    /// Pick a kind of wallet by its place in the list.
    Kind(u8),
    /// Show more kinds of wallet.
    MoreKinds,
    /// Step the number of signatures needed.
    Signatures(Count),
    /// Step the number of keys.
    Keys(Count),
    /// Go on to the seeds.
    Seeds,
    /// A way in over the open slot.
    Ways(faraday_ways_in::Press),
    /// The Account row's Change, or a step of its stepper.
    Account(Option<Count>),
    /// I have nothing to compare.
    NothingToCompare,
    /// The descriptor row.
    Descriptor,
    /// A way on from Done.
    Then(Then),
    /// Scan the wallet's description.
    Scan,
    /// **Copy files in** from the stick that is in.
    Stick,
    /// **Lock**, beside it where something held keeps the stick's files out.
    Lock,
    /// Not here, under the open slot of a description.
    NotHere,
    /// A slot marked Not here: open it again.
    Reopen(u8),
    /// Its xpub, under the open slot of a multisig with no description.
    ItsXpub,
    /// The Custom path row's Change.
    CustomPath,
    /// The Custom path row's Clear.
    ClearPath,
    /// Its xpub, typed.
    TypeXpub,
    /// The button under Keys' field.
    UseTyped,
    /// The account sheet's choice.
    Which(Account),
    /// The account sheet's Cancel, and closing it.
    WhichNot,
    /// The confirmation sheet's hold.
    Confirm,
    /// The confirmation sheet's Cancel, and closing it.
    Decline,
    /// A key of the confirmation sheet, by its place.
    Tick(u8),
    /// A key typed while Keys' field is focused, by the route from the root.
    FieldKey(faraday_port::event::Typed),
    /// A press on Keys' field.
    FieldAt(faraday_text_field::Press),
}

impl core::convert::From<Press> for Own {
    fn from(press: Press) -> Own {
        match press {
            Press::Vault(v) => Own::Vault(v),
            Press::Loaded(fp) => Own::Loaded(fp),
            Press::Kind(i) => Own::Kind(i),
            Press::MoreKinds => Own::MoreKinds,
            Press::Signatures(c) => Own::Signatures(c),
            Press::Keys(c) => Own::Keys(c),
            Press::Seeds => Own::Seeds,
            Press::Ways(p) => Own::Ways(p),
            Press::Account(by) => Own::Account(by),
            Press::NothingToCompare => Own::NothingToCompare,
            Press::Descriptor => Own::Descriptor,
            Press::Then(t) => Own::Then(t),
            Press::Scan => Own::Scan,
            Press::Stick => Own::Stick,
            Press::Lock => Own::Lock,
            Press::NotHere => Own::NotHere,
            Press::Reopen(k) => Own::Reopen(k),
            Press::ItsXpub => Own::ItsXpub,
            Press::CustomPath => Own::CustomPath,
            Press::ClearPath => Own::ClearPath,
            Press::TypeXpub => Own::TypeXpub,
            Press::UseTyped => Own::UseTyped,
            Press::Which(a) => Own::Which(a),
            Press::WhichNot => Own::WhichNot,
            Press::Confirm => Own::Confirm,
            Press::Decline => Own::Decline,
            Press::Tick(n) => Own::Tick(n),
            Press::FieldKey(t) => Own::Field(faraday_text_field::Msg::Key(t.key)),
            Press::FieldAt(p) => Own::Field(faraday_text_field::Msg::Press(p)),
        }
    }
}

/// Why the silent payments wallet the person chose from a Coldcard export was not added: the
/// session's own refusal, worded where it is shown.
#[derive(Public)]
pub struct NotAdded(pub(crate) Box<faraday_keys::Refusal>);

/// The wallet the confirmation sheet's hold added: its name and how many of its keys nothing
/// vouches for.
#[derive(Public)]
pub struct Added(pub(crate) Text, pub(crate) usize);

/// Why a scanned text gives no description: each a sentence the frame's note shows.
#[derive(Public, PartialEq, Eq)]
pub enum NotRead {
    /// No piece of a description and no wallet: `read_wallet`'s sentence, where it gave one.
    NotAWallet(Option<Text>),
    /// A key with no fingerprint and path.
    NoOrigin,
    /// One piece names this fingerprint twice.
    KeyTwice(Text),
    /// A piece of another wallet than the pieces in hand.
    OtherWallet,
    /// The key of this fingerprint has a version of another script than the wallet's.
    WrongScript(Text),
    /// The keys are of another network than the session's, or than the pieces in hand.
    Network,
    /// An export that does not say which of its keys is the wallet's.
    Ambiguous,
    /// More keys than any wallet holds.
    TooManyKeys,
    /// A wallet of a kind Restore does not make.
    Kind,
    /// The sheets in hand, with those the open vaults keep, make both of these wallets, by their
    /// names: neither is taken.
    TwoWallets(Text, Text),
    /// Its xpub's text is no extended public key.
    NotAKey,
    /// Its xpub is at another path than the kind's at the account: its path, the kind's.
    OtherPath(Text, Text),
    /// Its xpub is a key of another network than the session's.
    KeyNetwork,
    /// The key is one a slot already holds, whatever its origin: that slot, counted from 1.
    InHand(u8),
}

impl From<Unread> for NotRead {
    fn from(why: Unread) -> NotRead {
        use faraday_codec::pieces::Refusal as P;
        match why {
            Unread::NotAWallet(said) => NotRead::NotAWallet(Some(said)),
            Unread::Kind => NotRead::Kind,
            Unread::Network | Unread::Piece(P::Networks) => NotRead::Network,
            Unread::Piece(P::NotAPiece | P::NoPieces) => NotRead::NotAWallet(None),
            Unread::Piece(P::NoOrigin) => NotRead::NoOrigin,
            Unread::Piece(P::KeyTwice(fp)) => NotRead::KeyTwice(fp),
            Unread::Piece(P::OtherWallet) => NotRead::OtherWallet,
            Unread::Piece(P::WrongScript(fp)) => NotRead::WrongScript(fp),
            Unread::Piece(P::Ambiguous) => NotRead::Ambiguous,
            Unread::Piece(P::TooManyKeys) => NotRead::TooManyKeys,
        }
    }
}
