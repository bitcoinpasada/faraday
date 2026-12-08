use faraday_kernel::reveal::Reveal;
use faraday_kernel::{AtLock, Flow, Holds, Public, View};
use faraday_keys::Held;
use faraday_port::Text;
use faraday_vault::records::{field, kind};

use crate::Step;

/// Which BIP-85 application is derived, in the order the card lists them.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum App {
    /// Child words, a BIP-39 mnemonic.
    Words,
    /// A child private key in wallet import format.
    Wif,
    /// A child extended private key.
    Xprv,
    /// Child bytes shown as hexadecimal.
    Hex,
    /// A child password in base 64.
    Base64,
    /// A child password in base 85.
    Base85,
}

impl App {
    /// Every application, in the order the card lists them.
    pub const ALL: [App; 6] = [
        App::Words,
        App::Wif,
        App::Xprv,
        App::Hex,
        App::Base64,
        App::Base85,
    ];

    /// The least, the most and the first length (`main`'s `lengths`); none for Wif and Xprv.
    pub fn lengths(self) -> (usize, usize, usize) {
        use faraday_bip::bip85;
        match self {
            App::Words => (12, 24, 24),
            App::Hex => (bip85::HEX_BYTES.0, bip85::HEX_BYTES.1, 32),
            App::Base64 => (bip85::BASE64_LENGTHS.0, bip85::BASE64_LENGTHS.1, 21),
            App::Base85 => (bip85::BASE85_LENGTHS.0, bip85::BASE85_LENGTHS.1, 12),
            App::Wif | App::Xprv => (0, 0, 0),
        }
    }

    /// Whether the application takes a length (all but Wif and Xprv).
    pub fn has_length(self) -> bool {
        !matches!(self, App::Wif | App::Xprv)
    }
}

/// Where child words go once "Record it as a child seed?" is answered.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum To {
    /// Into the open vault.
    Vault,
    /// As a key of the session.
    Load,
}

/// The child on show: gone when hidden, when its card is left and at a lock. Hand-written: an
/// enum (rule A11).
pub(crate) enum Child {
    Hidden,
    Shown(Held<faraday_port::Text>),
}

impl AtLock for Child {
    fn holds(&self) -> Holds {
        Holds::secret(matches!(self, Child::Shown(_)))
    }

    fn hide(&mut self) {
        *self = Child::Hidden;
    }

    fn at_lock(&mut self) {
        *self = Child::Hidden;
    }
}

/// The flow's own state.
#[derive(AtLock)]
pub struct Bip85 {
    #[lock(public)]
    pub(crate) at: Step,
    #[lock(public)]
    pub(crate) done: [bool; 4],
    /// The key picked, by its fingerprint.
    #[lock(public)]
    pub(crate) key: Option<[u8; 4]>,
    #[lock(public)]
    pub(crate) app: App,
    #[lock(public)]
    pub(crate) length: usize,
    /// The index as typed: digits.
    #[lock(public)]
    pub(crate) index: Text,
    /// The derived value, while its eye is open.
    #[lock(shown)]
    pub(crate) child: Child,
    /// Taken anew at every edit; the vault's and the session's answers carry it.
    #[lock(public)]
    pub(crate) ticket: u32,
    /// The value's reveal: open only once the device check answered its own ask.
    #[lock(shown)]
    pub(crate) reveal: Reveal<()>,
    /// Child words wait at "Record it as a child seed?", to go where this says.
    #[lock(public)]
    pub(crate) asking: Option<To>,
    /// The child words were loaded as this key: the Value card ends on what the key is for.
    #[lock(public)]
    pub(crate) loaded: Option<[u8; 4]>,
    /// The key was taken as the only one loaded, and the person has pressed nothing since: a key
    /// coming or going before they do stands the flow again as the keys now stand.
    #[lock(public)]
    pub(crate) by_itself: bool,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Bip85>;

impl Bip85 {
    pub(crate) fn new() -> Bip85 {
        Bip85 {
            at: Step::Key,
            done: [false; 4],
            key: None,
            app: App::Words,
            length: App::Words.lengths().2,
            index: Text::of("0"),
            child: Child::Hidden,
            ticket: 0,
            reveal: Reveal::new(0),
            asking: None,
            loaded: None,
            by_itself: false,
        }
    }

    /// The index as a number BIP-85 takes.
    pub fn index(&self) -> Option<u32> {
        self.index
            .parse::<u32>()
            .ok()
            .filter(|i| *i <= faraday_bip::bip85::MAX_INDEX)
    }

    /// The key picked, by its fingerprint.
    pub fn key(&self) -> Option<[u8; 4]> {
        self.key
    }

    /// The value is on show.
    pub fn shown(&self) -> bool {
        matches!(self.child, Child::Shown(_)) && self.reveal.is_open(())
    }

    /// The value, lent to the drawing only while it shows.
    pub(crate) fn child(&self) -> Option<&str> {
        match &self.child {
            Child::Shown(v) if self.reveal.is_open(()) => Some(v.as_str()),
            Child::Shown(_) | Child::Hidden => None,
        }
    }
}

/// The name the open vault shows: its label, else the file it was opened from (as `main`'s Save
/// into named it); its label alone where the vault read has no name. What Save's button and its
/// refusals name.
pub(crate) fn vault_label(view: &View<'_>) -> Option<Text> {
    let id = view.vaults.current()?;
    if let Some(name) = view.vaults.name_of(id).filter(|n| !n.is_empty()) {
        return Some(name.clone());
    }
    view.vaults
        .open()
        .records(id)
        .of(kind::SLOT_LABEL)
        .find_map(|(_, r)| r.public_text(field::LABEL))
        .filter(|l| !l.is_empty())
        .map(Text::of)
}

/// The way to a vault where none is open (`main`'s `vault_way`).
pub(crate) enum VaultWay {
    /// No vault file in the Inbox or the Outbox: make one.
    Make,
    /// One vault file: unlock it, by its name.
    Unlock(Text),
    /// Several: unlock one.
    Several,
}

/// Which way to a vault the card offers: by the vault files the session holds.
pub(crate) fn vault_way(view: &View<'_>) -> VaultWay {
    let mut files = view
        .session
        .inbox()
        .iter()
        .chain(view.session.outbox())
        .filter(|f| f.kind == faraday_kernel::session::FileKind::Vault);
    match (files.next(), files.next()) {
        (None, _) => VaultWay::Make,
        (Some(one), None) => VaultWay::Unlock(one.name.clone()),
        (Some(_), Some(_)) => VaultWay::Several,
    }
}
