use faraday_bip::keys::Fingerprint;
use faraday_kernel::{AtLock, Flow, Public, Waiting};
use faraday_text::Text;

use crate::set::SetState;
use crate::target::Target;
use crate::update::Step;
use crate::value::{Eye, Typed, Value};
use crate::vault_key::VaultKeyRow;
use faraday_kernel::reveal::Reveal;

/// Why a press gave no value: the line in its place.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Failed {
    /// It did not read back as the same wallet.
    NotSameWallet,
    /// Any other reason.
    NotGiven,
}

/// How a SeedQR scanned back by Check my copy differs from the key's: the line it is said with.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Differs {
    /// The first word that differs, counting from one.
    Word(usize),
    /// It is another seed's SeedQR.
    AnotherSeed,
}

/// The entry card open on From: a source typed here rather than loaded as a key.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Entry {
    /// An LND aezeed's 24 words and its passphrase.
    Aezeed,
    /// A SLIP-39 set, one share at a time.
    Set,
}

/// The longest aezeed words typed, in characters: 24 words of at most 8 letters, spaced, with room.
const WORDS_MAX: usize = 250;
/// The longest SLIP-39 share typed: 33 words of at most 8 letters, spaced, with room.
const SHARE_MAX: usize = 400;

/// An empty box for the aezeed's words.
pub(crate) fn words_box() -> faraday_text_field::State {
    faraday_text_field::State::new(
        faraday_text_field::Rules::secret()
            .latin()
            .capped(WORDS_MAX),
    )
}

/// An empty box for one share.
pub(crate) fn share_box() -> faraday_text_field::State {
    faraday_text_field::State::new(
        faraday_text_field::Rules::secret()
            .latin()
            .capped(SHARE_MAX),
    )
}

/// An empty box for the aezeed's passphrase.
pub(crate) fn pass_box() -> faraday_pass_field::State {
    faraday_pass_field::State::new(
        faraday_pass_field::Kind::Lightning,
        faraday_pass_field::Where::Convert,
    )
}

/// The flow's own state: public facts, and the value with what shows and checks it.
#[derive(AtLock)]
pub struct Convert {
    #[lock(public)]
    pub(crate) at: Step,
    /// Which cards are done, by `Step::index`.
    #[lock(public)]
    pub(crate) done: [bool; 4],
    /// The key chosen.
    #[lock(public)]
    pub(crate) key: Option<Fingerprint>,
    #[lock(public)]
    pub(crate) other_forms: bool,
    /// The target pressed.
    #[lock(public)]
    pub(crate) target: Option<Target>,
    /// The target pressed has a Settings card in this session.
    #[lock(public)]
    pub(crate) settings: bool,
    /// The session's network was a test one when the target was pressed.
    #[lock(public)]
    pub(crate) test_net: bool,
    /// The share of a result of several that shows, from 0.
    #[lock(public)]
    pub(crate) part: usize,
    #[lock(public)]
    pub(crate) checkable: bool,
    #[lock(public)]
    pub(crate) failed: Option<Failed>,
    /// The Paths fact: each path the loaded wallets use from the key, worked out on the press.
    #[lock(public)]
    pub(crate) paths: Vec<(Text, Text)>,
    #[lock(public)]
    pub(crate) parts: u8,
    #[lock(public)]
    pub(crate) slip_t: u8,
    #[lock(public)]
    pub(crate) slip: Vec<(u8, u8)>,
    #[lock(public)]
    pub(crate) k: u8,
    #[lock(public)]
    pub(crate) n: u8,
    /// What the last comparison found, until the next key or press.
    #[lock(public)]
    pub(crate) found: Option<bool>,
    #[lock(public)]
    pub(crate) found_part: Option<usize>,
    /// How the last SeedQR scanned back differed, where it did.
    #[lock(public)]
    pub(crate) found_scan: Option<Differs>,
    /// The value made.
    #[lock(typed)]
    pub(crate) held: Option<Value>,
    /// The value's reveal: open only once the device check answered its own ask.
    #[lock(shown)]
    pub(crate) reveal: Reveal<()>,
    /// What the open value shows, made at the answer; read only while the reveal is open.
    #[lock(shown)]
    pub(crate) eye: Eye,
    /// Check my copy, while open.
    #[lock(typed)]
    pub(crate) check: Option<Typed>,
    /// The session's answer to the randomness asked.
    #[lock(session)]
    pub(crate) draw: Waiting,
    /// The source is the aezeed the session holds (`Keys::AEZEED_SOURCE`), not a loaded key;
    /// `key` is then the fingerprint of its seed.
    #[lock(public)]
    pub(crate) aezeed: bool,
    /// The session may hold an aezeed this flow asked for or chose and has not yet sent a forget
    /// for. It outlives a reset, so a cancel or a keys-changed reset still sends the forget at
    /// the next `Notice::Left`.
    #[lock(public)]
    pub(crate) owed: bool,
    /// The session's answer to the aezeed read asked.
    #[lock(session)]
    pub(crate) reading: Waiting,
    /// The source is the SLIP-39 set the session holds, which is no key: `key` is then none.
    #[lock(public)]
    pub(crate) set: Option<SetState>,
    /// As `owed`, for a SLIP-39 set.
    #[lock(public)]
    pub(crate) owed_set: bool,
    /// The session's answer to the share given.
    #[lock(session)]
    pub(crate) sharing: Waiting,
    /// The draws Rotate has asked again because the set's identifier came up.
    #[lock(public)]
    pub(crate) tries: u8,
    /// The key records of the open vaults whose key the session does not hold, worked out when
    /// the flow opened and when a vault changed.
    #[lock(public)]
    pub(crate) vault_keys: Vec<VaultKeyRow>,
    /// The session's answer to the vault key asked to load.
    #[lock(session)]
    pub(crate) loading: Waiting,
    /// The entry card open on From, if any.
    #[lock(public)]
    pub(crate) entry: Option<Entry>,
    /// The aezeed's words, as typed: kept until the session holds the aezeed read from them.
    #[lock(typed)]
    pub(crate) words: faraday_text_field::State,
    /// The aezeed's passphrase; empty is none.
    #[lock(typed)]
    pub(crate) pass: faraday_pass_field::State,
    /// Typing goes to the passphrase, not the words: the last box pressed.
    #[lock(public)]
    pub(crate) pass_focus: bool,
    /// The person typed in the aezeed's box this visit: Use a sample is gone for it.
    #[lock(public)]
    pub(crate) typed_words: bool,
    /// The share being typed: kept until the session holds it.
    #[lock(typed)]
    pub(crate) share: faraday_text_field::State,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Convert>;

impl Convert {
    /// A flow on From, or on To with `key` chosen.
    pub(crate) fn new(key: Option<Fingerprint>) -> Convert {
        Convert {
            at: if key.is_some() { Step::To } else { Step::From },
            done: [key.is_some(), false, false, false],
            key,
            other_forms: false,
            target: None,
            settings: false,
            test_net: false,
            part: 0,
            checkable: false,
            failed: None,
            reveal: Reveal::new(0),
            paths: Vec::new(),
            parts: 2,
            slip_t: 1,
            slip: vec![(2, 3)],
            k: 0,
            n: 1,
            found: None,
            found_part: None,
            found_scan: None,
            held: None,
            eye: Eye::Shut,
            check: None,
            draw: Waiting::default(),
            aezeed: false,
            owed: false,
            reading: Waiting::default(),
            set: None,
            owed_set: false,
            sharing: Waiting::default(),
            tries: 0,
            vault_keys: Vec::new(),
            loading: Waiting::default(),
            entry: None,
            words: words_box(),
            pass: pass_box(),
            pass_focus: false,
            typed_words: false,
            share: share_box(),
        }
    }

    /// The flow opened on `key`, as Explore opens it.
    pub fn on(key: Fingerprint) -> Convert {
        Convert::new(Some(key))
    }

    /// The text the open eye shows: none with the eye shut, or for a code.
    pub fn shown(&self) -> Option<&str> {
        match &self.eye {
            Eye::Open(t) if !t.is_empty() && self.reveal.is_open(()) => Some(t.as_str()),
            Eye::Open(_) | Eye::Shut => None,
        }
    }

    /// The code and its word count, while the eye is open on one.
    pub fn code(&self) -> Option<(&faraday_codec::qr::QrMatrix, usize)> {
        match (&self.eye, &self.held) {
            (Eye::Open(_), Some(Value::Code(m, words))) if self.reveal.is_open(()) => {
                Some((m, *words))
            }
            _ => None,
        }
    }

    /// What Check my copy has typed, while it is open.
    pub fn typed(&self) -> Option<&str> {
        self.check.as_ref().map(|c| c.text.as_str())
    }

    /// What the last comparison of a copy with the value found: `Some(true)` where it matched.
    pub fn found(&self) -> Option<bool> {
        self.found
    }

    /// Whether a value is held, masked or not.
    pub fn holds_value(&self) -> bool {
        self.held.is_some()
    }
}
