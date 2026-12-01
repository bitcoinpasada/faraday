//! The session's reads and changes: the key store, wallets, what waits, Inbox and Outbox, the
//! session's randomness (03 §7.1 to §7.3).

use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_keys::{Keys, Refusal};
use faraday_port::bytes::{Bytes, Entropy, EntropyBytes};
use faraday_port::storage::Sha256;
use faraday_psbt::MusigSession;
use faraday_text::{Text, secret::SecretText};

use super::change;
use crate::cx::Edits;
use crate::handle::{FileId, KeyId, WalletId};
use crate::message::Public;

/// The most random answers the session keeps waiting for a draw (`main`'s pool): a seal that
/// needs more waits for no more than this many (the pool refills as the seals draw).
pub const ANSWER_POOL: usize = 26;

pub trait Read {
    /// Reveals are `faraday-keys`' (K-1).
    fn keys(&self) -> &Keys;
    /// Fingerprint, name, held, sample, made online.
    fn key(&self, id: KeyId) -> Option<KeyView<'_>>;
    /// Public data only.
    fn wallets(&self) -> &[WalletView];
    fn wallet(&self, id: WalletId) -> Option<&WalletView>;
    /// PSBTs to sign, keys held for backup.
    fn waiting(&self) -> &[WaitingItem];
    fn inbox(&self) -> &[FileView];
    fn outbox(&self) -> &[FileView];
    fn seeded(&self) -> bool;
    /// How many of the system's random answers wait unused (each is 32 bytes): what the seals of
    /// a lock draw from (`main`'s `seal_answers_ready`).
    fn answers(&self) -> usize {
        0
    }
    /// What the person added of their own in this session, counted as it was taken (not secret;
    /// the session owner wipes it at a lock).
    fn own_counts(&self) -> OwnCounts {
        OwnCounts::default()
    }
    /// Counts every change to what the session holds; a memo's key (04, V13).
    fn edits(&self) -> Edits;
}

/// What the session shows of a key: public data only.
pub struct KeyView<'a> {
    pub fingerprint: Fingerprint,
    pub name: &'a Text,
    pub held: bool,
    pub sample: bool,
    pub made_online: bool,
}

/// Public data only: `main`'s `Wallet` holds no secret.
pub struct WalletView {
    pub id: WalletId,
    pub name: Text,
    pub policy: WalletPolicy,
    pub source: WalletSource,
    pub checked: bool,
    pub network: Network,
}

/// Where a wallet came from, as `present` words it: `main`'s `source` text and `Origin` in one.
#[derive(Public, PartialEq, Eq)]
pub enum WalletSource {
    /// Make a new wallet: "Made here", worded on its own.
    Made,
    /// Spend from a backup's own Typed words step.
    TypedWords,
    /// Seeds' own Typed seeds step.
    TypedSeeds,
    /// A vault's own wallet: the vault's name.
    Vault(Text),
    /// Anything else, as read: a file's name, a search.
    Named(Text),
}

/// A file held: its name, kind and whether it holds a secret; never its bytes or any text read
/// from them.
pub struct FileView {
    pub id: FileId,
    pub name: Text,
    pub kind: FileKind,
    pub secret: bool,
}

/// What a held file is, as the file classification reads it: `main`'s `wallet::FileKind`.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum FileKind {
    Psbt,
    Wallet,
    SecretWallet,
    KeyWithSecret,
    Transaction,
    Sheet,
    Message,
    Key,
    Words,
    Share,
    Vault,
    Entries,
    EfiImage,
    Kdbx,
    KdbxOther,
    Pdf,
    SeedPart,
    KeyLine,
    Text,
    Gpg,
    CoreWallet,
    KruxCode,
    Other,
}

/// One thing the session holds until it is dealt with.
pub enum WaitingItem {
    /// A PSBT waiting to be signed.
    Psbt(WalletId),
    /// A key held until its backup is written.
    Held(KeyId),
}

pub enum Changed {
    KeyCame(KeyId),
    KeyGone(KeyId),
    WalletCame(WalletId),
    WalletGone(WalletId),
    FileCame(FileId),
    FileGone(FileId),
    HeldReleased(KeyId),
    Network(Network),
}

/// A wallet of several keys comes in only through the sheet that shows its keys (F254): the
/// wallet the person is shown. The session checks it again at `ConfirmWallet`.
#[derive(Public)]
pub struct Confirm {
    pub policy: WalletPolicy,
    pub name: Option<Text>,
    pub source: WalletSource,
}

#[derive(Public)]
#[expect(
    clippy::large_enum_variant,
    reason = "the kernel's enums carry the domain's real types, which differ in size; a value is moved once"
)]
pub enum AddRefusal {
    Unconfirmed(Confirm),
    Refused(Refusal),
}

/// A key as it comes in: each variant a wiping type, moved in.
pub enum KeyInput {
    Words(SecretText),
    Seed(Bytes),
    Xprv(SecretText),
    Shares(Vec<SecretText>),
    /// The key of a codex32 set made here, taken from its finished work set: a wiping type,
    /// moved in.
    Codex32(faraday_keys::CodexKey),
}

/// Why a `Draw` gives no bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoRandomness {
    /// The system gave no seed or no answers in the time it is given (F102).
    System,
    /// More bytes than one draw gives: the most is 26 answers of 32 bytes.
    TooLong,
}

/// What `Sign` is answered with: the PSBT and the spend's MuSig2 round, moved back.
pub struct Signed {
    pub psbt: Bytes,
    pub round: Option<MusigSession>,
}

pub struct AddKey {
    pub key: KeyInput,
    pub passphrase: Option<SecretText>,
}

pub struct RemoveKey(pub KeyId);

pub struct RemoveAll;

pub struct AddWallet {
    pub policy: WalletPolicy,
    pub name: Option<Text>,
    pub source: WalletSource,
}

pub struct ConfirmWallet(pub Confirm);

/// The named way a wallet comes in with no sheet (F254, `main`'s `add_kept`): the person's own
/// records, a vault's wallets and the public samples. The session's other refusals stand.
pub struct AddKept {
    pub policy: WalletPolicy,
    pub name: Option<Text>,
    pub source: WalletSource,
}

/// The keys a vault's load job worked out, moved in whole with what their records say of them
/// (a codex32 set, a parent, Seed XOR, SLIP-39, made online): the one way a vault's keys come in,
/// since a key's words do not leave `faraday-keys` (F70). The session adds each key the store
/// takes, and refuses the whole set worked out on another network.
pub struct AddLoaded(pub faraday_keys::job::KeysLoaded);

/// What `AddLoaded` added: the handles of the keys that joined, in the order they came, and why
/// each key of the load was left out.
pub struct Loaded {
    pub keys: Vec<KeyId>,
    pub refused: Vec<Refusal>,
}

pub struct RemoveWallet(pub WalletId);

pub struct RenameWallet {
    pub wallet: WalletId,
    pub name: Text,
}

pub struct MarkChecked(pub WalletId);

/// Whether the passphrase makes the fingerprint `key` from the words of the loaded key with that
/// fingerprint: the session works it out in a job of its own (a key's words never leave it), and
/// answers `true` for a match; false for a key not loaded or with no words. The passphrase is
/// moved in and wiped when the job ends.
pub struct CheckPassphrase {
    pub key: [u8; 4],
    pub passphrase: SecretText,
}

pub struct Follow(pub Network);

/// `Follow`'s answer (03 §7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followed {
    /// The network is of the session's kind: go on and send the change that takes it.
    Same,
    /// The session moves: the scope restarts in this network's mode (05 §1.1).
    Moves(Network),
}

pub struct Sign {
    pub wallet: WalletId,
    pub psbt: Bytes,
    pub round: Option<MusigSession>,
}

pub struct Draw {
    /// What the bytes are for.
    pub what: &'static str,
    pub n: usize,
}

/// The adapter's entropy.
pub struct Seed(pub Entropy);

/// A source a person adds randomness from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnSource {
    /// Camera frames; the count is frames.
    Camera,
    /// Dice rolls; the count is rolls.
    Dice,
    /// Coin flips; the count is flips.
    Coins,
    /// Cards drawn; the count is cards.
    Cards,
    /// Pointer moves and keys typed; the count is events.
    PointerKeys,
}

/// A lock puts the source back on the first one listed.
impl crate::AtLock for OwnSource {
    fn holds(&self) -> crate::Holds {
        crate::Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = OwnSource::Camera;
    }
}

/// What a person added in this session, counted as it was taken: a count says what was taken, not
/// how strong it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnCounts {
    pub camera_frames: u32,
    pub dice_rolls: u32,
    pub coin_flips: u32,
    pub cards: u32,
    pub pointer_keys: u32,
    /// Batches taken in all.
    pub times: u32,
    /// The last batch taken: its source and its count.
    pub last: Option<(OwnSource, u32)>,
}

impl OwnCounts {
    /// Whether anything was added.
    pub fn any(&self) -> bool {
        self.times > 0
    }
}

/// A batch of the person's own randomness: what it came from, how many entries it holds and its
/// commitment, which goes into the person's accumulator. A batch of nothing adds no randomness
/// and is neither counted nor mixed.
pub struct AddOwn {
    pub source: OwnSource,
    pub n: u32,
    pub commitment: EntropyBytes,
}

/// A file put in the Outbox. `secret` is the person's hold (F129, "Hold to save without
/// encryption"): only a file that says so may read as a secret, and it is kept in
/// `FileView::secret`. A file that reads as a secret without it is refused.
pub struct PutOutbox {
    pub name: Text,
    pub bytes: Bytes,
    pub secret: bool,
}

pub struct TakeFile(pub FileId);

pub struct RemoveFile(pub FileId);

pub struct RenameFile {
    pub file: FileId,
    pub name: Text,
}

pub struct MarkWritten {
    pub file: FileId,
    pub sha: Sha256,
}

/// A key and its copy written.
pub struct Hold(pub KeyId);

pub struct Release(pub KeyId);

pub enum Change {
    AddKey(AddKey),
    RemoveKey(RemoveKey),
    RemoveAll(RemoveAll),
    AddWallet(AddWallet),
    ConfirmWallet(ConfirmWallet),
    AddKept(AddKept),
    AddLoaded(AddLoaded),
    RemoveWallet(RemoveWallet),
    RenameWallet(RenameWallet),
    MarkChecked(MarkChecked),
    CheckPassphrase(CheckPassphrase),
    Follow(Follow),
    Sign(Sign),
    Draw(Draw),
    Seed(Seed),
    AddOwn(AddOwn),
    PutOutbox(PutOutbox),
    TakeFile(TakeFile),
    RemoveFile(RemoveFile),
    RenameFile(RenameFile),
    MarkWritten(MarkWritten),
    Hold(Hold),
    Release(Release),
}

#[expect(
    clippy::large_enum_variant,
    reason = "the kernel's enums carry the domain's real types, which differ in size; a value is moved once"
)]
pub enum Done {
    AddKey(Result<KeyId, Refusal>),
    RemoveKey(Result<(), Refusal>),
    RemoveAll(Result<(), Refusal>),
    AddWallet(Result<WalletId, AddRefusal>),
    ConfirmWallet(Result<WalletId, Refusal>),
    AddKept(Result<WalletId, Refusal>),
    AddLoaded(Result<Loaded, Refusal>),
    RemoveWallet(Result<(), Refusal>),
    RenameWallet(Result<(), Refusal>),
    MarkChecked(Result<(), Refusal>),
    CheckPassphrase(bool),
    Follow(Result<Followed, Refusal>),
    Sign(Result<Signed, Refusal>),
    Draw(Result<Bytes, NoRandomness>),
    Seed(()),
    AddOwn(()),
    PutOutbox(Result<FileId, Refusal>),
    TakeFile(Result<Bytes, Refusal>),
    RemoveFile(Result<(), Refusal>),
    RenameFile(Result<(), Refusal>),
    MarkWritten(Result<(), Refusal>),
    Hold(()),
    Release(()),
}

change!(Session, AddKey => Result<KeyId, Refusal>, Err(Refusal::NoSuchFile));
change!(Session, RemoveKey => Result<(), Refusal>, Err(Refusal::NoSuchFile));
change!(Session, RemoveAll => Result<(), Refusal>, Err(Refusal::NoSuchFile));
change!(Session, AddWallet => Result<WalletId, AddRefusal>, Err(AddRefusal::Refused(Refusal::NoSuchFile)));
change!(Session, ConfirmWallet => Result<WalletId, Refusal>, Err(Refusal::NoSuchFile));
change!(Session, AddKept => Result<WalletId, Refusal>, Err(Refusal::NoSuchFile));
change!(Session, AddLoaded => Result<Loaded, Refusal>, Err(Refusal::NoSuchFile));
change!(Session, RemoveWallet => Result<(), Refusal>, Err(Refusal::NoSuchFile));
change!(Session, RenameWallet => Result<(), Refusal>, Err(Refusal::NoSuchFile));
change!(Session, MarkChecked => Result<(), Refusal>, Err(Refusal::NoSuchFile));
change!(Session, CheckPassphrase => bool, false);
change!(Session, Follow => Result<Followed, Refusal>, Err(Refusal::NoSuchFile));
change!(Session, Sign => Result<Signed, Refusal>, Err(Refusal::SigningUnavailable));
change!(Session, Draw => Result<Bytes, NoRandomness>, Err(NoRandomness::System));
change!(Session, Seed => (), ());
change!(Session, AddOwn => (), ());
change!(Session, PutOutbox => Result<FileId, Refusal>, Err(Refusal::NoSuchFile));
change!(Session, TakeFile => Result<Bytes, Refusal>, Err(Refusal::NoSuchFile));
change!(Session, RemoveFile => Result<(), Refusal>, Err(Refusal::NoSuchFile));
change!(Session, RenameFile => Result<(), Refusal>, Err(Refusal::NoSuchFile));
change!(Session, MarkWritten => Result<(), Refusal>, Err(Refusal::NoSuchFile));
change!(Session, Hold => (), ());
change!(Session, Release => (), ());
