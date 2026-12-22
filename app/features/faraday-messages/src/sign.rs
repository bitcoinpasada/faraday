//! Sign a message: the flow and the rules that come before the key (`main`'s
//! `Session::sign_message`, `screens/message.rs`, `state.rs`'s `message_*`).
//!
//! The flow runs every refusal that comes before the key, then sends the session owner a
//! `SignMessage` (rule A35: a feature builds no signing job) with a ticket of its own, takes
//! only the answer carrying the live ticket, and shows a signature only once it verifies for
//! the receive address asked for and the message written. While the owner signs, every press
//! is refused: the flow's own by `refuses` (rule A26), Back and Cancel by the runner.

use faraday_kernel::session::{
    Admit, FileKind, MessageAt, MessageRefusal, Placed, PublicFile, PutOutboxBeside, ReadFile,
    SignMessage, WaitingItem, WalletView,
};
use faraday_kernel::shared::HeldFiles;
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, CarryName, CarryValue, CodeOf, Ctx, Ending, FileId, FlowFx,
    FlowMsg, Message, Notice, Onward, Public, ScanFor, StepFlow, Steps, View, WalletId,
};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_psbt::message::{Error, Format as Standard, Signed, signed_text, verify};
use faraday_text::secret::SecretText;
use faraday_text_field::Rules;
use faraday_text_field::visible::{first_line, visible};

use crate::Out;
use crate::check::Why;

/// BIP-322 or BIP-137.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Format {
    /// BIP 322, the signature that works for every address type.
    Bip322,
    /// BIP 137, the older signature for single-key addresses.
    Bip137,
}

impl Format {
    pub(crate) fn standard(self) -> Standard {
        match self {
            Format::Bip322 => Standard::Bip322,
            Format::Bip137 => Standard::Bip137,
        }
    }
}

/// The four cards, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SignStep {
    /// The sign flow's step for choosing the address.
    Address,
    /// The sign flow's step for the message text.
    Text,
    /// The sign flow's step for the signature format.
    Format,
    /// The sign flow's last step: the signature.
    Signature,
}

const ORDER: [SignStep; 4] = [
    SignStep::Address,
    SignStep::Text,
    SignStep::Format,
    SignStep::Signature,
];

impl SignStep {
    fn index(self) -> usize {
        match self {
            SignStep::Address => 0,
            SignStep::Text => 1,
            SignStep::Format => 2,
            SignStep::Signature => 3,
        }
    }
}

/// Why a wallet is not signed with, or a press is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SignRefusal {
    /// No wallet of that name (`wallet_no_such_wallet`).
    NoSuchWallet,
    /// A wallet that is not a plain single key (`message_single_key_only`).
    NotSingleKey,
    /// The session owner refused a wallet that is not single-key (`wallet_messages_are`).
    MessagesAre,
    /// The session owner is signing: a press that would change the request is refused
    /// (`messages_signing_waits`).
    Waiting,
    /// A single-key wallet whose key is not loaded here (`message_key_not_held`).
    KeyNotHeld,
    /// Its key waits for its backup (`message_waits_backup`).
    WaitsBackup,
    /// The wallet has no key (`wallet_the_wallet_has`).
    NoKey,
    /// The key has no fingerprint, so no origin (`wallet_the_wallet_s_xpub`).
    NoOrigin,
    /// The key has no path (`wallet_the_wallet_s`).
    NoPath,
    /// No wallet is chosen (`message_none_chosen`).
    NoneChosen,
    /// No message is written (`message_not_written`).
    NotWritten,
    /// The format cannot sign for this wallet's script (`message_error_unsupported_format`).
    FormatNotAllowed,
    /// Its key is held for its backup, said by the key's fingerprint (`message_waits_backup`).
    Held([u8; 4]),
    /// The wallet's key is not loaded here (`wallet_the_wallet_s_key`).
    KeyNotLoaded,
    /// The key signs for another address than the wallet's (`wallet_not_your_key`).
    NotYourKey([u8; 4]),
    /// The key gives no public key at the path (`message_key_cannot_derive`).
    CannotDerive([u8; 4]),
    /// The key gives another address at the path (`message_key_not_this_address`).
    NotThisAddress([u8; 4]),
    /// The signing refused, or its signature does not verify for the address and the message
    /// (`message_error_*`).
    Signing(Why),
    /// A lock dropped the signing and then stopped (`sign_lock_stopped`).
    LockStopped,
    /// The text file chosen in Files is no longer in the Inbox, or could not be read
    /// (`decode_file_gone`).
    FileGone,
    /// The text file chosen in Files is not text (`address_check_not_text`).
    NotText,
    /// A message typed here is not signed yet, so no other takes its place.
    Typed,
    /// A message longer than the field takes.
    TooLong,
}

/// The most bytes of a message the field takes (`main`'s field had no cap; a signature is made
/// over the whole text, so this is one a screen of text is far under).
const MESSAGE_MOST: usize = 100_000;

/// A signature made and checked: the address it is for, the signature and its format.
#[derive(Public, PartialEq, Eq)]
pub struct Signature {
    pub address: Text,
    pub signature: Text,
    pub format: Format,
}

/// "messages.signed-files": the signed messages' files and the keys that signed them, so a file
/// held back for its key's backup stays held after a lock, as the file stays in the Outbox
/// (`main`'s `signed-files` entry). Not `any_mode`: a lock that changes the mode empties the
/// Outbox too.
pub const SIGNED_FILES: CarryName = CarryName::new("messages.signed-files", false, false);

/// A signed message's file in the Outbox and the key that signed it (`main`'s `SignedFile`). The
/// key is told by its fingerprint: the session's view of a key gives no more that lasts a lock.
#[derive(Public, PartialEq, Eq)]
pub struct SignedFile {
    name: Text,
    key: [u8; 4],
    /// Its key was seen waiting for its backup and has not been seen loaded and not waiting
    /// since: the file is held back from the stick (`main`'s `held`).
    held: bool,
}

#[cfg(test)]
impl SignedFile {
    /// A file noted as signed by the key of `key`, held where `held`.
    pub(crate) fn noted(name: &str, key: [u8; 4], held: bool) -> SignedFile {
        SignedFile {
            name: Text::of(name),
            key,
            held,
        }
    }
}

/// A loaded key's address a check found, signed at the key's full path (`MessageAt::Key`,
/// `main`'s `sign_message_at`): a single-key wallet's change address, or an address of a key's
/// standard account outside any wallet. Public: a fingerprint, a path, a script and an address.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct KeyAt(MessageAt);

faraday_kernel::plain_at_lock!(KeyAt);

impl KeyAt {
    /// The address at a key's full path; `None` for a wallet's receive address.
    fn of(at: MessageAt) -> Option<KeyAt> {
        matches!(at, MessageAt::Key { .. }).then_some(KeyAt(at))
    }

    fn fingerprint(&self) -> [u8; 4] {
        match &self.0 {
            MessageAt::Key { fingerprint, .. } => fingerprint.0,
            MessageAt::Wallet { .. } => [0; 4],
        }
    }

    fn address(&self) -> Text {
        match &self.0 {
            MessageAt::Key { address, .. } => address.duplicate(),
            MessageAt::Wallet { .. } => Text::default(),
        }
    }

    /// The formats the address's script signs in.
    fn formats(&self) -> &'static [Standard] {
        match &self.0 {
            MessageAt::Key { script, .. } => Standard::for_script(*script),
            MessageAt::Wallet { .. } => &[],
        }
    }

    /// The key's full path, as the Address card shows it: `m/84h/0h/0h/1/3`.
    pub(crate) fn path(&self) -> Text {
        match &self.0 {
            MessageAt::Key { path, .. } => Text::of(&format!("m/{path}").replace('\'', "h")),
            MessageAt::Wallet { .. } => Text::default(),
        }
    }
}

/// Every signed file noted, as a lock carries them.
#[derive(Public, PartialEq, Eq)]
pub struct SignedFiles(pub Vec<SignedFile>);

impl CarryValue for SignedFiles {
    /// For each file: its name's length in two bytes, the name, the fingerprint and the hold.
    fn encode(&self) -> Bytes {
        let mut out = Vec::new();
        for f in &self.0 {
            let name = f.name.as_str().as_bytes();
            // A name too long for two bytes is no file name of the Outbox's: it is not carried.
            let Ok(len) = u16::try_from(name.len()) else {
                continue;
            };
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(name);
            out.extend_from_slice(&f.key);
            out.push(u8::from(f.held));
        }
        Bytes::new(out)
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let mut files = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            let (len, tail) = rest.split_first_chunk::<2>()?;
            let len = usize::from(u16::from_le_bytes(*len));
            let name = std::str::from_utf8(tail.get(..len)?).ok()?;
            let tail = tail.get(len..)?;
            let (key, tail) = tail.split_first_chunk::<4>()?;
            let (held, tail) = tail.split_first()?;
            files.push(SignedFile {
                name: Text::of(name),
                key: *key,
                held: match held {
                    0 => false,
                    1 => true,
                    _ => return None,
                },
            });
            rest = tail;
        }
        Some(SignedFiles(files))
    }
}

/// The session owner's answer, the signature or the refusal as the flow words it.
fn answered(answer: Result<Signed, MessageRefusal>) -> Result<Signature, SignRefusal> {
    match answer {
        Ok(signed) => Ok(Signature {
            address: signed.address,
            signature: signed.signature,
            format: Format::of(signed.format),
        }),
        Err(why) => Err(refusal_of(why)),
    }
}

fn why_of(e: Error) -> Why {
    match e {
        Error::UnsupportedFormat => Why::UnsupportedFormat,
        Error::UnsupportedVariant => Why::UnsupportedVariant,
        Error::UnsupportedAddress => Why::UnsupportedAddress,
        Error::Malformed => Why::Malformed,
        Error::Invalid => Why::Invalid,
    }
}

/// The session owner's refusal, as the flow words it (`main`'s `Session::sign_message`).
fn refusal_of(r: MessageRefusal) -> SignRefusal {
    match r {
        MessageRefusal::Held(fp) => SignRefusal::Held(fp.0),
        MessageRefusal::Gone => SignRefusal::NoSuchWallet,
        MessageRefusal::NotSingle => SignRefusal::MessagesAre,
        MessageRefusal::NoFingerprint => SignRefusal::NoOrigin,
        MessageRefusal::NoOrigin | MessageRefusal::Index => SignRefusal::NoPath,
        MessageRefusal::NotLoaded(_) => SignRefusal::KeyNotLoaded,
        MessageRefusal::NotYourKey(fp) => SignRefusal::NotYourKey(fp.0),
        MessageRefusal::CannotDerive(fp) => SignRefusal::CannotDerive(fp.0),
        MessageRefusal::NotThisAddress(fp) => SignRefusal::NotThisAddress(fp.0),
        MessageRefusal::Format(e) => SignRefusal::Signing(why_of(e)),
        MessageRefusal::Stopped => SignRefusal::LockStopped,
    }
}

/// The Sign a message's state.
#[derive(AtLock)]
pub struct SignFlow {
    #[lock(public)]
    at: SignStep,
    #[lock(public)]
    done: [bool; 4],
    #[lock(public)]
    wallet: Option<WalletId>,
    /// Opened from a key's details: the wallets of that key alone, by fingerprint.
    #[lock(public)]
    of_key: Option<[u8; 4]>,
    /// The chosen wallet's name, kept for the choice line (a wallet's name is public).
    #[lock(public)]
    named: Text,
    /// The receive address's index.
    #[lock(public)]
    index: u32,
    /// The address a check found at a key's full path, signed there instead of a wallet's receive
    /// address: a change address, or an address of a key's standard account.
    #[lock(session)]
    key: Option<KeyAt>,
    /// The message: typed, scanned or pasted. It may itself be a seed; a lock empties it.
    #[lock(typed)]
    field: faraday_text_field::State,
    /// The receive address the signature is asked for, worked out when the wallet or the index
    /// changes; empty where there is none to show (no wallet, or its key waits for its backup).
    #[lock(public)]
    address: Text,
    /// The signature made, and checked for `address` and the message.
    #[lock(public)]
    signed: Option<Signature>,
    /// The session owner is asked and has not answered.
    #[lock(public)]
    signing: bool,
    /// The live ticket: taken anew at every edit and every ask; only its answer is taken.
    #[lock(public)]
    ticket: u32,
    /// The message made visible (hidden and direction characters marked) for the Signature
    /// card, worked out when the signature is taken; it is the message, so a lock empties it.
    #[lock(typed)]
    shown: SecretText,
    #[lock(public)]
    format: Format,
    #[lock(public)]
    problem: Option<SignRefusal>,
    /// The signed message's file, under the name the Outbox gave it, once the session placed it.
    #[lock(public)]
    file: Option<Text>,
    /// The text file of the Inbox being read for the message, until the session answers.
    #[lock(public)]
    reading: Option<FileId>,
    /// The session refused the file (the message reads as a secret): the take-away holds neither
    /// the file nor the code.
    #[lock(public)]
    file_refused: bool,
    /// The take-away's Write was pressed for the file: once it leaves the Outbox it is written.
    #[lock(public)]
    wrote: bool,
    /// Every signed message's file still in the Outbox and the key that signed it: kept beyond
    /// the flow begun anew, and carried over a lock.
    #[lock(public)]
    files: Vec<SignedFile>,
}

/// The flow's own messages.
#[derive(Message)]
pub enum SignOwn {
    /// Begin: the wallet already chosen (from a wallet's card) or the first offered, and the
    /// wallets of one key alone where opened from its details.
    Begin {
        /// The wallet already chosen, if any.
        wallet: Option<WalletId>,
        /// The fingerprint of the one key whose wallets are offered, if any.
        of_key: Option<[u8; 4]>,
    },
    /// Begin at an address Check an address found (`main`'s `sign_message_at`), the message
    /// next: a wallet's receive address with that wallet and index chosen, any other at the key's
    /// full path.
    At(MessageAt),
    /// A wallet picked: moves on to the message.
    Wallet(WalletId),
    /// The receive index one up or one down.
    Index(i8),
    /// The message a scan read, a secret text from the scan on: it may itself be a seed.
    /// Withheld from the log.
    #[withheld]
    Scanned(SecretText),
    /// A key or a press on the field the message is typed in. Withheld: it carries typed
    /// characters.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// The session owner's answer to the signing, its refusal worded here.
    /// It carries the ticket of the ask it answers.
    Signed(u32, Result<Signature, SignRefusal>),
    /// A read card's **Sign this message**: begins afresh with the text as the message. Withheld:
    /// it is what a scan read.
    #[withheld]
    Text(SecretText),
    /// Files' **Sign this message** on a text file of the Inbox: begins afresh and reads the file,
    /// its words the message.
    File(FileId),
    /// The session's answer to the read of that file, for the ticket that asked. Withheld: the
    /// bytes are the message.
    #[withheld]
    Read(u32, FileId, Result<Bytes, KeysRefusal>),
    /// The session's answer to the put of the signed message's file, for the ticket that asked:
    /// the name the Outbox gave it, or none where it refused the file.
    Placed(u32, Option<Text>),
    /// The take-away's Write to the stick.
    Write,
    /// The take-away's Show as QR.
    Qr,
    /// Scan the message.
    Scan,
    /// A format picked: moves on.
    Format(Format),
    /// Sign.
    Sign,
    /// Another message, from the beginning.
    Another,
}

/// The value an answered step shows.
#[derive(Public, PartialEq, Eq)]
pub enum SignAnswer {
    /// The wallet chosen.
    Wallet(Text),
    /// The message written.
    Written(Text),
    /// The format chosen.
    Format(Format),
}

/// The farthest receive index a wallet is stepped to.
const MOST: i64 = 9999;

/// The first key's fingerprint bytes.
fn first_fingerprint(w: &WalletView) -> Option<[u8; 4]> {
    Some(w.policy.keys().first()?.fingerprint()?.0)
}

/// Whether the wallet's first key is loaded.
fn key_loaded(view: &View<'_>, w: &WalletView) -> bool {
    first_fingerprint(w).is_some_and(|fp| view.session.keys().position_of(fp).is_some())
}

/// Whether the key of this fingerprint is held for its backup.
fn key_waits(view: &View<'_>, fp: [u8; 4]) -> bool {
    view.session.waiting().iter().any(|item| {
        matches!(item, WaitingItem::Held(id)
            if view.session.key(*id).is_some_and(|k| k.held && k.fingerprint.0 == fp))
    })
}

/// Whether the wallet's first key is held for its backup.
fn waits(view: &View<'_>, w: &WalletView) -> bool {
    first_fingerprint(w).is_some_and(|fp| key_waits(view, fp))
}

/// The wallets a message is offered for: single-key, key loaded, not waiting for its backup.
pub(crate) fn offered(view: &View<'_>) -> Vec<WalletId> {
    view.session
        .wallets()
        .iter()
        .filter(|w| w.policy.single_key() && key_loaded(view, w) && !waits(view, w))
        .map(|w| w.id)
        .collect()
}

/// Whether Sign a message has a wallet to offer. A lookup.
#[must_use]
pub fn offers(view: &View<'_>) -> bool {
    !offered(view).is_empty()
}

/// Whether the wallet is listed when Sign a message is opened from a key's details: only the
/// wallets whose first key is that key (`main`'s `message_lists`).
pub(crate) fn lists(of_key: Option<[u8; 4]>, w: &WalletView) -> bool {
    of_key.is_none_or(|fp| first_fingerprint(w) == Some(fp))
}

/// The wallets offered, those of `of_key` alone where it is given.
fn offered_of(view: &View<'_>, of_key: Option<[u8; 4]>) -> Vec<WalletId> {
    offered(view)
        .into_iter()
        .filter(|id| view.session.wallet(*id).is_some_and(|w| lists(of_key, w)))
        .collect()
}

/// What a wallet pick is refused for (`screens/message.rs:134-152`).
pub(crate) fn pick(view: &View<'_>, id: WalletId) -> Option<SignRefusal> {
    let Some(w) = view.session.wallet(id) else {
        return Some(SignRefusal::NoSuchWallet);
    };
    if w.policy.single_key() && key_loaded(view, w) {
        waits(view, w).then_some(SignRefusal::WaitsBackup)
    } else if w.policy.single_key() {
        Some(SignRefusal::KeyNotHeld)
    } else {
        Some(SignRefusal::NotSingleKey)
    }
}

/// What `Session::sign_message_at` refuses before the key is used: a key not loaded here, or one
/// held for its backup.
fn key_refusal(view: &View<'_>, fp: [u8; 4]) -> Option<SignRefusal> {
    if view.session.keys().position_of(fp).is_none() {
        Some(SignRefusal::KeyNotLoaded)
    } else if key_waits(view, fp) {
        Some(SignRefusal::WaitsBackup)
    } else {
        None
    }
}

/// Everything `Session::sign_message` refuses before the key is used, and the path the key
/// would sign at: the origin, then the receive chain, then the index.
fn path_of(
    view: &View<'_>,
    id: WalletId,
    index: u32,
) -> Result<faraday_psbt::bitcoin::bip32::DerivationPath, SignRefusal> {
    use faraday_psbt::bitcoin::bip32::ChildNumber;
    let w = view.session.wallet(id).ok_or(SignRefusal::NoSuchWallet)?;
    if !w.policy.single_key() {
        return Err(SignRefusal::MessagesAre);
    }
    let key = w.policy.keys().first().ok_or(SignRefusal::NoKey)?;
    let fp = key.fingerprint().ok_or(SignRefusal::NoOrigin)?;
    if view.session.keys().position(fp).is_none() {
        return Err(SignRefusal::KeyNotHeld);
    }
    if waits(view, w) {
        return Err(SignRefusal::WaitsBackup);
    }
    let origin = key.path().ok_or(SignRefusal::NoPath)?;
    let child = |n| ChildNumber::from_normal_idx(n).map_err(|_| SignRefusal::NoPath);
    Ok(origin.child(child(0)?).child(child(index)?))
}

impl SignFlow {
    pub(crate) fn new() -> SignFlow {
        SignFlow {
            at: SignStep::Address,
            done: [false; 4],
            wallet: None,
            of_key: None,
            named: Text::default(),
            index: 0,
            key: None,
            field: faraday_text_field::State::new(Rules::public().capped(MESSAGE_MOST)),
            address: Text::default(),
            signed: None,
            signing: false,
            ticket: 0,
            shown: SecretText::new(),
            format: Format::Bip322,
            problem: None,
            file: None,
            file_refused: false,
            reading: None,
            wrote: false,
            files: Vec::new(),
        }
    }

    /// Closes `s` as done and opens the first step not done.
    fn next(&mut self, s: SignStep) {
        self.done[s.index()] = true;
        if let Some(n) = ORDER.into_iter().find(|n| !self.done[n.index()]) {
            self.at = n;
        }
    }

    /// Keeps the chosen wallet's name for the choice line.
    fn name_wallet(&mut self, view: &View<'_>) {
        self.named = match self.wallet.and_then(|id| view.session.wallet(id)) {
            Some(w) => w.name.duplicate(),
            None => Text::default(),
        };
    }

    /// Any change before the signature drops it.
    fn drop_signature(&mut self) {
        self.done[SignStep::Signature.index()] = false;
        self.problem = None;
        self.signed = None;
        self.file = None;
        self.file_refused = false;
        self.wrote = false;
        self.signing = false;
        self.ticket = self.ticket.wrapping_add(1);
    }

    /// Works out the whole message with its hidden and direction characters marked, for the
    /// Signature card; called wherever the text changes.
    fn mark_message(&mut self) {
        self.shown = SecretText::of(&visible(self.field.secret().as_str()));
    }

    /// A flow begun anew keeps the ticket going, so an answer of the flow before is never live,
    /// and the signed files noted, which outlive the flow.
    fn renew(&mut self) {
        let ticket = self.ticket;
        let files = std::mem::take(&mut self.files);
        *self = SignFlow::new();
        self.ticket = ticket.wrapping_add(1);
        self.files = files;
    }

    /// Begun afresh: the wallet already chosen or the first offered, of one key's wallets where
    /// `of_key` names it.
    fn begin(&mut self, wallet: Option<WalletId>, of_key: Option<[u8; 4]>, cx: &Ctx<'_>) {
        self.renew();
        self.of_key = of_key;
        let chosen = wallet.filter(|id| offered_of(&cx.view, of_key).contains(id));
        self.wallet = chosen.or_else(|| offered_of(&cx.view, of_key).first().copied());
        self.name_wallet(&cx.view);
        if chosen.is_some() {
            self.done[SignStep::Address.index()] = true;
            self.at = SignStep::Text;
        }
        self.fit_format(&cx.view);
        self.show_address(cx);
    }

    /// Whether the flow can begin afresh with `text`: [`crate::State::takes_text`].
    pub(crate) fn takes_text(&self, text: &SecretText) -> Result<(), SignRefusal> {
        if !self.field.is_empty() && self.signed.is_none() {
            return Err(SignRefusal::Typed);
        }
        if text.len() > MESSAGE_MOST {
            return Err(SignRefusal::TooLong);
        }
        Ok(())
    }

    /// Files' **Sign this message**: begun afresh, the text file is read under a ticket of its
    /// own, and its words become the message once the session answers.
    fn ask_file(&mut self, id: FileId, cx: &Ctx<'_>) -> FlowFx<SignFlow> {
        self.begin(None, None, cx);
        self.reading = Some(id);
        FlowFx::<SignFlow>::none().change(ReadFile(id), (self.ticket, id), |(ticket, id), done| {
            FlowMsg::Own(SignOwn::Read(ticket, id, done))
        })
    }

    /// The session's answer to the text file's read: only the live ask's is taken; a file gone or
    /// not text is said on the card, and its words fill the message.
    fn read(&mut self, ticket: u32, id: FileId, done: Result<Bytes, KeysRefusal>, cx: &Ctx<'_>) {
        if ticket != self.ticket || self.reading != Some(id) {
            return;
        }
        self.reading = None;
        let Ok(bytes) = done else {
            self.problem = Some(SignRefusal::FileGone);
            return;
        };
        match std::str::from_utf8(bytes.expose()) {
            Ok(text) => self.fill(SecretText::of(text), cx),
            Err(_) => self.problem = Some(SignRefusal::NotText),
        }
    }

    /// Begun at an address a check found, the message next: a wallet's receive address with the
    /// wallet and the index chosen, any other at the key's full path, named by that path.
    fn begin_at(&mut self, at: MessageAt, cx: &Ctx<'_>) {
        self.renew();
        match at {
            MessageAt::Wallet { wallet, index } => {
                self.wallet = Some(wallet);
                self.index = index;
                self.name_wallet(&cx.view);
            }
            key @ MessageAt::Key { .. } => {
                self.key = KeyAt::of(key);
                self.named = self.key.as_ref().map(KeyAt::path).unwrap_or_default();
            }
        }
        self.done[SignStep::Address.index()] = true;
        self.at = SignStep::Text;
        self.fit_format(&cx.view);
        self.show_address(cx);
    }

    /// Whether an address is chosen: a wallet's, or one at a key's full path.
    fn chose(&self) -> bool {
        self.wallet.is_some() || self.key.is_some()
    }

    /// The fingerprint of the key that signs: the key's of the address, or the wallet's first.
    fn signer(&self, view: &View<'_>) -> Option<[u8; 4]> {
        match &self.key {
            Some(key) => Some(key.fingerprint()),
            None => self
                .wallet
                .and_then(|id| view.session.wallet(id))
                .and_then(first_fingerprint),
        }
    }

    /// The session's answer to the put of the live signature's file: its name in the Outbox,
    /// noted with the key that signed, or none where it refused the file.
    fn placed(&mut self, ticket: u32, name: Option<Text>, view: &View<'_>) {
        if self.signed.is_none() || ticket != self.ticket {
            return;
        }
        self.file_refused = name.is_none();
        if let Some(name) = &name {
            self.note_file(name, view);
        }
        self.sync_files(view);
        self.file = name;
    }

    /// Notes the signed message's file the Outbox placed under `name`, with the key that signed.
    fn note_file(&mut self, name: &Text, view: &View<'_>) {
        let Some(key) = self.signer(view) else {
            return;
        };
        self.files.retain(|f| f.name != *name);
        self.files.push(SignedFile {
            name: name.duplicate(),
            key,
            held: false,
        });
    }

    /// Takes the keys waiting now and the keys loaded (`main`'s `sync_holds`): a file whose key
    /// waits for its backup is held back from here on, and one whose key is loaded and not
    /// waiting, its backup done, is not; a file no longer in the Outbox is forgotten. Called at
    /// every notice and when a file is placed.
    fn sync_files(&mut self, view: &View<'_>) {
        let outbox = view.session.outbox();
        self.files
            .retain(|f| outbox.iter().any(|o| o.name == f.name));
        for f in &mut self.files {
            if key_waits(view, f.key) {
                f.held = true;
            } else if view.session.keys().position_of(f.key).is_some() {
                f.held = false;
            }
        }
    }

    /// Whether the file the take-away holds is held back for its key's backup.
    #[must_use]
    pub fn file_held(&self) -> bool {
        self.file
            .as_ref()
            .is_some_and(|name| self.files.iter().any(|f| f.held && f.name == *name))
    }

    /// Asks the session owner to sign at the address chosen (a receive address by the wallet, an
    /// address a check found at the key's full path), and answers with the signature or the
    /// refusal in `SignOwn::Signed`.
    fn ask(&mut self) -> FlowFx<SignFlow> {
        if self.signing {
            return FlowFx::<SignFlow>::none();
        }
        let at = match (&self.key, self.wallet) {
            (Some(key), _) => key.0.clone(),
            (None, Some(wallet)) => MessageAt::Wallet {
                wallet,
                index: self.index,
            },
            (None, None) => return FlowFx::<SignFlow>::none(),
        };
        self.signing = true;
        self.problem = None;
        self.signed = None;
        self.file = None;
        self.file_refused = false;
        self.wrote = false;
        self.ticket = self.ticket.wrapping_add(1);
        FlowFx::<SignFlow>::none().change(
            SignMessage {
                at,
                text: Text::of(self.field.secret().as_str()),
                format: self.format.standard(),
            },
            self.ticket,
            |ticket, answer| FlowMsg::Own(SignOwn::Signed(ticket, answered(answer))),
        )
    }

    /// The message filled whole (typed elsewhere, pasted or scanned): the signature goes.
    fn fill(&mut self, text: SecretText, cx: &Ctx<'_>) {
        let _ =
            faraday_text_field::update(&mut self.field, faraday_text_field::Msg::Fill(text), cx);
        self.drop_signature();
        self.mark_message();
    }

    /// A key or a press on the message's field: a change of the text drops the signature.
    fn typed(&mut self, m: faraday_text_field::Msg, cx: &Ctx<'_>) -> FlowFx<SignFlow> {
        let before = self.field.secret().clone();
        let fx = faraday_text_field::update(&mut self.field, m, cx)
            .lift(|m| FlowMsg::Own(SignOwn::Field(m)), |never| match never {});
        if !before.ct_eq(self.field.secret()) {
            self.drop_signature();
            self.mark_message();
        }
        fx
    }

    /// Costs an address derivation. Works out the address shown for the wallet, the chain and the
    /// index, or none where the wallet cannot sign or its key waits for its backup.
    fn show_address(&mut self, cx: &Ctx<'_>) {
        self.address = Text::default();
        if let Some(key) = &self.key {
            // The address the check found: the session signs only where the key gives it at the
            // path. None is shown while the key waits for its backup, as for a wallet.
            if !key_waits(&cx.view, key.fingerprint()) {
                self.address = key.address();
            }
            return;
        }
        let Some(id) = self.wallet else { return };
        let Some(w) = cx.view.session.wallet(id) else {
            return;
        };
        if !w.policy.single_key() || waits(&cx.view, w) {
            return;
        }
        let network = cx.view.session.keys().network();
        if let Ok(address) = w.policy.address_at(cx.compute, network, false, self.index) {
            self.address = faraday_text::text!("{}", address);
        }
    }

    /// The session owner's answer: a signature is shown only once it verifies for the address it
    /// was asked for and the message. Costs a verification.
    fn signed(
        &mut self,
        ticket: u32,
        answer: Result<Signature, SignRefusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<SignFlow> {
        let none = FlowFx::<SignFlow>::none();
        // Only the live ask's answer: a change or a later ask took another ticket.
        if !self.signing || ticket != self.ticket {
            return none;
        }
        self.signing = false;
        match answer {
            Err(why) => self.problem = Some(why),
            Ok(made) => match self.verified(&made, cx) {
                Ok(()) => {
                    self.problem = None;
                    let put = self.put_file(&made);
                    self.signed = Some(made);
                    return put;
                }
                Err(why) => self.problem = Some(why),
            },
        }
        none
    }

    /// The signed message as a file in the Outbox, put beside any file of its name: the file the
    /// take-away holds. The session refuses it where the message reads as a secret.
    fn put_file(&self, made: &Signature) -> FlowFx<SignFlow> {
        let tail = made.address.len().saturating_sub(6);
        let text = signed_text(
            made.address.as_str(),
            made.signature.as_str(),
            self.field.secret().as_str(),
        );
        FlowFx::<SignFlow>::none().change(
            PutOutboxBeside {
                name: faraday_text::text!("message-{}.txt", &made.address.as_str()[tail..]),
                bytes: Bytes::new(text.as_str().as_bytes().to_vec()),
                admit: Admit::Public(PublicFile::SignedMessage),
            },
            self.ticket,
            |ticket, done: Result<Placed, faraday_keys::Refusal>| {
                FlowMsg::Own(SignOwn::Placed(ticket, done.ok().map(|p| p.name)))
            },
        )
    }

    /// The signed message's text, which the file holds and the code carries.
    fn signed_message(&self) -> Option<Text> {
        let made = self.signed.as_ref()?;
        Some(signed_text(
            made.address.as_str(),
            made.signature.as_str(),
            self.field.secret().as_str(),
        ))
    }

    /// Whether `made` is for the receive address asked for and verifies for the message.
    fn verified(&self, made: &Signature, cx: &Ctx<'_>) -> Result<(), SignRefusal> {
        let fingerprint = self.signer(&cx.view).unwrap_or_default();
        if made.address != self.address {
            return Err(SignRefusal::NotYourKey(fingerprint));
        }
        let network = cx.view.session.keys().network();
        let address = made
            .address
            .parse::<faraday_psbt::bitcoin::Address<_>>()
            .ok()
            .and_then(|a| a.require_network(network.into()).ok())
            .ok_or(SignRefusal::Signing(Why::Invalid))?;
        verify(&address, self.field.secret().as_str(), &made.signature)
            .map(|_| ())
            .map_err(|e| SignRefusal::Signing(why_of(e)))
    }

    /// A format the chosen wallet's script can sign in: the current one if it can, else the
    /// first it can (a nested or legacy wallet does not open on BIP-322).
    fn fit_format(&mut self, view: &View<'_>) {
        let Some(allowed) = self.formats(view) else {
            return;
        };
        if !allowed.contains(&self.format.standard())
            && let Some(first) = allowed.first()
        {
            self.format = Format::of(*first);
        }
    }

    /// The formats the address chosen signs in, by its script; none while none is chosen.
    fn formats(&self, view: &View<'_>) -> Option<&'static [Standard]> {
        match &self.key {
            Some(key) => Some(key.formats()),
            None => self
                .wallet
                .and_then(|id| view.session.wallet(id))
                .map(|w| Standard::for_script(w.policy.script_type())),
        }
    }

    fn allows(&self, view: &View<'_>, format: Format) -> bool {
        self.formats(view)
            .is_none_or(|allowed| allowed.contains(&format.standard()))
    }

    /// The wallet chosen, and the index.
    pub fn chosen(&self) -> Option<(WalletId, u32)> {
        Some((self.wallet?, self.index))
    }

    /// The path of the address a check found, where the key signs at its full path: shown in
    /// place of the receive index.
    #[must_use]
    pub fn key_path(&self) -> Option<Text> {
        self.key.as_ref().map(KeyAt::path)
    }

    /// The message as written.
    pub fn message(&self) -> &faraday_text_field::State {
        &self.field
    }

    /// The key whose wallets alone are listed, where opened from a key's details.
    pub fn of_key(&self) -> Option<[u8; 4]> {
        self.of_key
    }

    /// The signature made and checked.
    pub fn signature(&self) -> Option<&Signature> {
        self.signed.as_ref()
    }

    /// The whole message with its hidden and direction characters marked, once signed.
    pub fn shown(&self) -> &str {
        self.shown.as_str()
    }

    /// The receive address asked for; empty where there is none.
    pub fn address(&self) -> &Text {
        &self.address
    }

    /// The format chosen.
    pub fn format(&self) -> Format {
        self.format
    }

    /// The last refusal the flow shows.
    pub fn file(&self) -> Option<&Text> {
        self.file.as_ref()
    }

    /// Whether the session refused the signed message's file.
    #[must_use]
    pub fn file_refused(&self) -> bool {
        self.file_refused
    }

    /// Whether the take-away's Write was pressed for the file.
    #[must_use]
    pub fn wrote(&self) -> bool {
        self.wrote
    }

    /// What refused the last ask, if anything.
    #[must_use]
    pub fn problem(&self) -> Option<SignRefusal> {
        self.problem
    }
}

impl StepFlow for SignFlow {
    type Step = SignStep;
    type Own = SignOwn;
    type Out = Out;
    type Refusal = SignRefusal;
    type Answer = SignAnswer;
    const JOBS: &'static [faraday_kernel::JobKind] =
        &[faraday_kernel::JobKind("session.sign_message")];

    fn steps(&self) -> Steps<SignStep> {
        Steps {
            list: ORDER.to_vec(),
            known: true,
        }
    }

    fn begins(m: &SignOwn) -> bool {
        matches!(
            m,
            SignOwn::Begin { .. } | SignOwn::At { .. } | SignOwn::File(_) | SignOwn::Text(_)
        )
    }

    fn at(&self) -> SignStep {
        self.at
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: SignStep) -> Option<&'static str> {
        Some(match s {
            SignStep::Address => "message.address",
            SignStep::Text => "message.text",
            SignStep::Format => "message.format",
            SignStep::Signature => "message.sign",
        })
    }

    fn answer(&self, s: SignStep) -> Option<SignAnswer> {
        match s {
            SignStep::Address => self
                .chose()
                .then(|| SignAnswer::Wallet(self.named.duplicate())),
            SignStep::Text => {
                let line = first_line(self.field.secret().as_str());
                (!line.is_empty()).then(|| SignAnswer::Written(Text::of(&line)))
            }
            SignStep::Format => {
                (self.done[s.index()] || self.at == s).then_some(SignAnswer::Format(self.format))
            }
            SignStep::Signature => None,
        }
    }

    fn back_stop(&self) -> Option<SignStep> {
        None
    }

    fn running(&self) -> bool {
        self.signing || self.reading.is_some()
    }

    fn begun(&self) -> bool {
        self.done.iter().any(|d| *d) || !self.field.is_empty()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    /// The signed files a lock carried: their holds stand until a key is seen again.
    fn start(carried: &mut Carried, _cx: &Ctx<'_>) -> (SignFlow, FlowFx<SignFlow>) {
        let mut flow = SignFlow::new();
        if let Some(SignedFiles(files)) = carried.take(SIGNED_FILES) {
            flow.files = files;
        }
        (flow, FlowFx::<SignFlow>::none())
    }

    /// The signed files noted, so a hold outlives the lock.
    fn carry(&mut self, into: &mut Carried) {
        if !self.files.is_empty() {
            into.put(SIGNED_FILES, &SignedFiles(self.files.clone()));
        }
    }

    /// The files of the fields, and each signed message's file held back for its key's backup
    /// (`main`'s `message_file_waits`): the stick visit leaves it out of the ticks and the write.
    fn held_in(&self, into: &mut HeldFiles) {
        AtLock::held_files(self, into);
        for f in self.files.iter().filter(|f| f.held) {
            into.add(f.name.as_str());
        }
    }

    fn onward(&self, _view: &View<'_>) -> Onward<SignRefusal> {
        match self.at {
            SignStep::Address => Onward::of((!self.chose()).then_some(SignRefusal::NoneChosen)),
            SignStep::Text => Onward::of(self.field.is_empty().then_some(SignRefusal::NotWritten)),
            // A single choice moves on by itself; the signature is the end.
            SignStep::Format | SignStep::Signature => Onward::Hidden,
        }
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<SignFlow>, SignRefusal> {
        match self.at {
            SignStep::Address if !self.chose() => return Err(SignRefusal::NoneChosen),
            SignStep::Text if self.field.is_empty() => return Err(SignRefusal::NotWritten),
            SignStep::Address | SignStep::Text | SignStep::Format => self.next(self.at),
            SignStep::Signature => {}
        }
        Ok(FlowFx::<SignFlow>::none())
    }

    fn back(&mut self) -> Back {
        match ORDER.iter().position(|s| *s == self.at) {
            Some(i) if i > 0 => {
                self.at = ORDER[i - 1];
                Back::Stepped
            }
            _ => Back::Leave,
        }
    }

    fn open(&mut self, s: SignStep) -> bool {
        if !(self.done[s.index()] || self.at == s) {
            return false;
        }
        self.at = s;
        true
    }

    fn own(&mut self, m: SignOwn, cx: &Ctx<'_>) -> FlowFx<SignFlow> {
        let none = FlowFx::<SignFlow>::none();
        match m {
            SignOwn::Begin { wallet, of_key } => self.begin(wallet, of_key, cx),
            SignOwn::File(id) => return self.ask_file(id, cx),
            SignOwn::Text(text) => {
                self.begin(None, None, cx);
                self.fill(text, cx);
            }
            SignOwn::Read(ticket, id, done) => self.read(ticket, id, done, cx),
            SignOwn::At(at) => self.begin_at(at, cx),
            // Choosing a wallet leaves an address a check found.
            SignOwn::Wallet(id) => {
                self.wallet = Some(id);
                self.name_wallet(&cx.view);
                self.index = 0;
                self.key = None;
                self.drop_signature();
                self.fit_format(&cx.view);
                self.show_address(cx);
                self.next(SignStep::Address);
            }
            // An address at a key's full path has no index to step.
            SignOwn::Index(_) if self.key.is_some() => return none,
            SignOwn::Index(by) => {
                let to = (i64::from(self.index) + i64::from(by)).clamp(0, MOST);
                self.index = u32::try_from(to).unwrap_or(0);
                self.drop_signature();
                self.show_address(cx);
            }
            SignOwn::Scanned(text) => self.fill(text, cx),
            // Only the Text card shows the field: a key on another card is not the message's.
            SignOwn::Field(_) if self.at != SignStep::Text => return none,
            SignOwn::Field(m) => return self.typed(m, cx),
            SignOwn::Signed(ticket, answer) => return self.signed(ticket, answer, cx),
            SignOwn::Placed(ticket, name) => self.placed(ticket, name, &cx.view),
            SignOwn::Write => {
                let Some(name) = self.file.as_ref().map(Text::duplicate) else {
                    return none;
                };
                self.wrote = true;
                return none.out(Out::Write(name));
            }
            SignOwn::Qr => {
                if self.file_refused {
                    return none;
                }
                let Some(text) = self.signed_message() else {
                    return none;
                };
                return none.out(Out::Code(CodeOf::Message, text));
            }
            SignOwn::Scan => return none.out(Out::Scan(ScanFor::Message)),
            SignOwn::Format(format) => {
                self.format = format;
                self.drop_signature();
                self.next(SignStep::Format);
            }
            // Every rule before the key held (`refuses`): the session owner signs.
            SignOwn::Sign => return self.ask(),
            SignOwn::Another => {
                let of_key = self.of_key;
                self.renew();
                self.of_key = of_key;
                self.wallet = offered_of(&cx.view, of_key).first().copied();
                self.name_wallet(&cx.view);
                self.fit_format(&cx.view);
                self.show_address(cx);
            }
        }
        none
    }

    /// Every notice (a key loaded or gone, a backup's hold let go, a file gone) keeps the signed
    /// files' holds in step with the keys.
    /// A page left keeps the message typed and its signature until a lock (A13); a read still
    /// out is let go.
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<SignFlow> {
        if matches!(n, Notice::Left) {
            self.reading = None;
        }
        self.sync_files(&cx.view);
        FlowFx::<SignFlow>::none()
    }

    /// The person ended the flow: the message typed, its marked copy and its signature go; the
    /// ticket moves on, so an answer of a signing still out is never live, and a step that needs
    /// the message goes back to the text.
    fn discard(&mut self) {
        self.field = faraday_text_field::State::new(Rules::public().capped(MESSAGE_MOST));
        self.shown = SecretText::new();
        self.reading = None;
        self.drop_signature();
        self.done[SignStep::Text.index()] = false;
        if matches!(self.at, SignStep::Format | SignStep::Signature) {
            self.at = SignStep::Text;
        }
    }

    fn refuses(&self, m: &SignOwn, view: &View<'_>) -> Option<SignRefusal> {
        // While the session owner signs, only its answer and a new beginning are taken.
        if self.signing
            && !matches!(
                m,
                SignOwn::Signed(..) | SignOwn::Begin { .. } | SignOwn::File(_)
            )
        {
            return Some(SignRefusal::Waiting);
        }
        match m {
            SignOwn::Wallet(id) | SignOwn::At(MessageAt::Wallet { wallet: id, .. }) => {
                pick(view, *id)
            }
            SignOwn::At(MessageAt::Key { fingerprint, .. }) => key_refusal(view, fingerprint.0),
            SignOwn::File(id) if !text_file(view, *id) => Some(SignRefusal::FileGone),
            // A file held back for its key's backup goes neither to the stick nor on a code.
            SignOwn::Write | SignOwn::Qr if self.file_held() => Some(SignRefusal::WaitsBackup),
            SignOwn::Format(f) => (!self.allows(view, *f)).then_some(SignRefusal::FormatNotAllowed),
            SignOwn::Sign => {
                if !self.chose() {
                    return Some(SignRefusal::NoneChosen);
                }
                if self.field.is_empty() {
                    return Some(SignRefusal::NotWritten);
                }
                if !self.allows(view, self.format) {
                    return Some(SignRefusal::FormatNotAllowed);
                }
                match (&self.key, self.wallet) {
                    (Some(key), _) => key_refusal(view, key.fingerprint()),
                    (None, Some(id)) => path_of(view, id, self.index).err(),
                    (None, None) => Some(SignRefusal::NoneChosen),
                }
            }
            SignOwn::Begin { .. }
            | SignOwn::File(_)
            | SignOwn::Read(..)
            | SignOwn::Index(_)
            | SignOwn::Scanned(_)
            | SignOwn::Text(_)
            | SignOwn::Field(_)
            | SignOwn::Signed(..)
            | SignOwn::Placed(..)
            | SignOwn::Write
            | SignOwn::Qr
            | SignOwn::Scan
            | SignOwn::Another => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}

/// Whether the file is in the Inbox and was read as plain text: the files Files offers to sign.
pub(crate) fn text_file(view: &View<'_>, id: FileId) -> bool {
    view.session
        .inbox()
        .iter()
        .any(|f| f.id == id && f.kind == FileKind::Text)
}
