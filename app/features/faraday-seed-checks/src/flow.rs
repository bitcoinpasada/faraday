//! My seed makes my wallet's state: the card open, what each card holds and the Result worked
//! out (`main`'s `seed_check::area`). The seed itself is held by `faraday-keys`' check slot, in
//! a store of the flow's own (as Sweep holds its key); the typed words stay here only until the
//! Passphrase card has read them, and the passphrase is taken again through
//! `Keys::check_reread`.

use faraday_bip::bip39::Language;
use faraday_bip::keys::{Fingerprint, ScriptType};
use faraday_kernel::{AtLock, Holds};
use faraday_keys::Keys;
use faraday_pass_field as pass;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_ways_in as ways;

use crate::account::Account;
use crate::made::Made;
use crate::path::PathError;

/// The cards of the flow, in order.
pub mod step {
    pub const SEED: u8 = 0;
    pub const PASSPHRASE: u8 = 1;
    pub const ACCOUNT: u8 = 2;
    pub const RESULT: u8 = 3;
    pub const COUNT: usize = 4;
}

/// What the Seed card read of the key held: public values.
#[derive(Clone, Copy)]
pub(crate) struct Facts {
    pub(crate) fingerprint: Fingerprint,
    pub(crate) with_pass: bool,
    pub(crate) words: Option<usize>,
}

/// Why a card does not go on.
pub enum Problem {
    /// The words are not a BIP-39 seed.
    NotSeed,
    /// A word is on no list: its place and the list it was looked up in.
    NotInList { at: u16, language: u8 },
    /// The words do not make a mnemonic.
    Mnemonic(faraday_bip::bip39::Error),
    /// The key store refused.
    Keys(faraday_keys::Refusal),
    /// The path typed does not read.
    Path(PathError),
}

/// One open flow.
pub struct Flow {
    pub(crate) open: u8,
    /// The flow is Check a multisig setup's: only the Seed and Passphrase cards.
    pub(crate) for_check: bool,
    pub(crate) ways: ways::State,
    /// The words are being typed.
    pub(crate) typing: bool,
    /// A scan was asked for and its answer is waited for: one answer is taken, once.
    pub(crate) scanning: bool,
    /// The words taken, until the Passphrase card has read them.
    pub(crate) words: SecretText,
    /// Words were taken (or are held by the check) and the passphrase is to come.
    pub(crate) typed: bool,
    /// The passphrase fields are shown.
    pub(crate) adding: bool,
    pub(crate) pass: pass::State,
    pub(crate) problem: Option<Problem>,
    /// The check's key: a store of the flow's own, never one of the session's keys.
    pub(crate) keys: Keys,
    pub(crate) facts: Option<Facts>,
    pub(crate) path_open: bool,
    pub(crate) path: Text,
    pub(crate) path_focus: bool,
    pub(crate) script: ScriptType,
    pub(crate) picked: Option<(Text, Text)>,
    pub(crate) account: Option<Account>,
    pub(crate) made: Option<Made>,
    /// The xpub is shown plain, not in its SLIP-132 spelling.
    pub(crate) plain: bool,
    /// The code of the xpub (0) or the first receive address (1) shown under the Result.
    pub(crate) code: Option<(u8, faraday_codec::qr::QrMatrix)>,
}

impl Flow {
    pub(crate) fn new(keys: Keys, for_check: bool, on_keys: bool) -> Flow {
        Flow {
            open: step::SEED,
            for_check,
            ways: ways::State::new(on_keys),
            typing: false,
            scanning: false,
            words: SecretText::new(),
            typed: false,
            adding: false,
            pass: pass::State::pair(pass::Kind::Bip39),
            problem: None,
            keys,
            facts: None,
            path_open: false,
            path: Text::default(),
            path_focus: false,
            script: ScriptType::NativeSegwit,
            picked: None,
            account: None,
            made: None,
            plain: false,
            code: None,
        }
    }

    /// Whether card `k` has its answer.
    pub(crate) fn answered(&self, k: u8) -> bool {
        match k {
            step::SEED => self.typed || self.facts.is_some(),
            step::PASSPHRASE => self.facts.is_some(),
            step::ACCOUNT => self.picked.is_some(),
            _ => self.made.is_some(),
        }
    }

    /// Whether card `k` can be opened: the one before it is filled.
    pub(crate) fn reaches(&self, k: u8) -> bool {
        match k {
            step::SEED => true,
            step::PASSPHRASE => self.answered(step::SEED),
            step::ACCOUNT => self.facts.is_some(),
            _ => self.made.is_some(),
        }
    }

    /// The language the typed words are in.
    pub(crate) fn language(&self) -> Language {
        self.ways.grid().language()
    }

    /// Whether the flow holds a secret: words, a passphrase or a word typed, or the key.
    pub(crate) fn holds_secret(&self) -> bool {
        !self.words.is_empty()
            || self.pass.holds_any()
            || self.ways.grid().holds_any()
            || self.keys.check_facts().is_some()
    }
}

/// Words typed into the Seed card, the passphrase pair and the key the check holds.
impl AtLock for Flow {
    fn holds(&self) -> Holds {
        Holds {
            kept: self.keys.check_facts().is_some(),
            typed: !self.words.is_empty() || self.pass.holds_any() || self.ways.grid().holds_any(),
            session: false,
            asks_first: None,
        }
    }

    /// The passphrase's eye closes and the word grid's secrets leave the screen; what was typed
    /// stays.
    fn hide(&mut self) {
        AtLock::hide(&mut self.pass);
        AtLock::hide(&mut self.ways);
    }

    fn at_lock(&mut self) {
        self.keys.check_forget();
        self.words.clear();
        AtLock::at_lock(&mut self.pass);
        AtLock::at_lock(&mut self.ways);
    }
}
