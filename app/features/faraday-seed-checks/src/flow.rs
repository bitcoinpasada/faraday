//! My seed makes my wallet's state: the card open, what each card holds and the Result worked
//! out (`main`'s `seed_check::area`). The seed itself is held by `faraday-keys`' check slot, in
//! a store of the flow's own (as Sweep holds its key); the typed words stay here only until the
//! Passphrase card has read them, and the passphrase is taken again through
//! `Keys::check_reread`.

use faraday_bip::bip39::Language;
use faraday_bip::keys::{Fingerprint, ScriptType};
use faraday_forms::Form;
use faraday_kernel::session::Mark;
use faraday_kernel::{AtLock, Holds, KeyId, Public, Waiting, Wiped};
use faraday_keys::Keys;
use faraday_pass_field as pass;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_ways_in::check::Checking;
use faraday_ways_in::correct::{Correction, Step as Fix};
use faraday_ways_in::{self as ways, Clash, PartProblem, Parts};

use crate::account::Account;
use crate::made::Made;
use crate::path::PathError;

/// The cards of the flow, in order.
pub mod step {
    /// Check a multisig setup's first card: the setup.
    pub const SETUP: u8 = 0;
    pub const SEED: u8 = 1;
    pub const PASSPHRASE: u8 = 2;
    pub const ACCOUNT: u8 = 3;
    pub const RESULT: u8 = 4;
}

/// The cards of the flow as the runner names them (03 §9): `step::` holds the same cards as
/// numbers, which the flow keeps its open card in.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Check a multisig setup's card for the setup.
    Setup,
    /// The card for the seed words.
    Seed,
    /// The card for the passphrase.
    Passphrase,
    /// The card for the account.
    Account,
    /// The card for the result.
    Result,
}

impl Step {
    pub(crate) fn number(self) -> u8 {
        match self {
            Step::Setup => step::SETUP,
            Step::Seed => step::SEED,
            Step::Passphrase => step::PASSPHRASE,
            Step::Account => step::ACCOUNT,
            Step::Result => step::RESULT,
        }
    }

    pub(crate) fn of(k: u8) -> Step {
        match k {
            step::SETUP => Step::Setup,
            step::SEED => Step::Seed,
            step::PASSPHRASE => Step::Passphrase,
            step::ACCOUNT => Step::Account,
            _ => Step::Result,
        }
    }
}

/// That a card has its answer: what it says is read from the flow when drawn, so no secret is
/// held here.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The setup is read.
    Setup,
    /// The words are taken, or the key is read.
    Words,
    /// The key is read, with or without a passphrase.
    Key,
    /// An account is chosen.
    Account,
    /// The Result is worked out.
    Made,
}

/// What the Seed card read of the key held: public values.
#[derive(Clone, Copy)]
pub(crate) struct Facts {
    pub(crate) fingerprint: Fingerprint,
    pub(crate) with_pass: bool,
    pub(crate) words: Option<usize>,
    /// The session's key this is, taken as loaded; `None` where the check holds a key of its own.
    pub(crate) loaded: Option<KeyId>,
    /// What the key carries where a string of it came by a correction (`docs/CODEX32.md` §8.4).
    pub(crate) mark: Option<Mark>,
}

/// Why a card does not go on.
pub enum Problem {
    /// The words are not a BIP-39 seed.
    NotSeed,
    /// A word is on no list: its place and the list it was looked up in.
    NotInList { at: u16, language: u8 },
    /// A box of the words is empty, with a word after it: its place.
    EmptyBox(u16),
    /// The words do not make a mnemonic.
    Mnemonic(faraday_bip::bip39::Error),
    /// What was typed is no part of a key.
    Part(PartProblem),
    /// The SLIP-39 shares in make no seed.
    Shares(faraday_bip::slip39::Error),
    /// The codex32 strings in make no seed.
    Strings(faraday_bip::codex32::Error),
    /// The key store refused.
    Keys(faraday_keys::Refusal),
    /// The path typed does not read.
    Path(PathError),
    /// The setup is refused: the line why, which names nothing of it.
    Setup(Text),
}

impl From<faraday_word_grid::Fault> for Problem {
    fn from(fault: faraday_word_grid::Fault) -> Problem {
        match fault {
            faraday_word_grid::Fault::NotInList { at, language } => {
                Problem::NotInList { at, language }
            }
            faraday_word_grid::Fault::Empty { at } => Problem::EmptyBox(at),
        }
    }
}

/// The setup Check a multisig setup's Setup card read from a code: public, the wallet it reads
/// as and its Result, worked out once as it is read.
pub(crate) struct Setup {
    /// The wallet it reads as.
    pub(crate) policy: faraday_bip::policy::WalletPolicy,
    /// What the Result shows of it.
    pub(crate) worked: crate::multisig_check::Worked,
    /// Where it came from, as the Setup row and the wallet added from it name it: "Scanned", the
    /// file's name or the loaded wallet's.
    pub(crate) source: Text,
    /// The checksum the setup's text gave, which held: the confirmation sheet shows it.
    pub(crate) given: Option<Text>,
    /// The person's tick of each key, one per key of the policy, as compared with its own device
    /// (F286): the Result's own, merged into the wallet by key when it is added.
    pub(crate) ticks: Vec<bool>,
}

/// One open flow.
pub struct Flow {
    /// A flow was begun and not yet ended: before that the page is not shown.
    pub(crate) begun: bool,
    pub(crate) open: u8,
    /// The flow is Check a multisig setup's: the Setup card, then the Seed and Passphrase cards.
    pub(crate) for_check: bool,
    /// The setup read on the Setup card.
    pub(crate) setup: Option<Setup>,
    /// The Setup card's scan was asked for and its answer is waited for: taken once.
    pub(crate) setup_scan: bool,
    pub(crate) ways: ways::State,
    /// The words, or the parts of the form chosen, are being typed.
    pub(crate) typing: bool,
    /// The shares, strings or parts typed on the Seed card, until they make the key.
    pub(crate) parts: Wiped<Parts>,
    /// A codex32 string at an index already in, waiting for its answer.
    pub(crate) clash: Option<Clash>,
    /// The codex32 form's error correction, off when the form opens (`docs/CODEX32.md` §8.4).
    pub(crate) correction: Correction,
    /// The codex32 form's Check a string (`docs/CODEX32.md` §8.3).
    pub(crate) string_check: Checking,
    /// The SLIP-39 shares in are taken and wait for their passphrase.
    pub(crate) shares: bool,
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
    /// Keep this key was sent: the change whose answer is waited for (the check has left `keys`
    /// in it). Any other answer is dropped.
    pub(crate) keeping: Waiting,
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
    /// The Result's Compare with the wallet app's, while it is open.
    pub(crate) compare: Option<crate::compare::Comparing>,
    /// Compare was sent: the change whose answer is waited for (the check has left `keys` in
    /// it). Its tickets go on counting while the compare is closed and opened again.
    pub(crate) comparing: Waiting,
    /// The file From Files asked for: the ask whose answer is waited for.
    pub(crate) taking: Waiting,
    /// The seed or share file Files' Check a backup gave, while its bytes are asked for.
    pub(crate) filing: Waiting,
    /// Check a multisig setup: Check a seed against it was pressed, and its Seed and Passphrase
    /// questions stand after the Result until the answer is worked out.
    pub(crate) checking: bool,
    /// Check a multisig setup: what the seed given is to the setup. The seed itself is dropped as
    /// soon as this is worked out; its public facts stay for its rows.
    pub(crate) seed_answer: Option<crate::multisig_check::SeedAnswer>,
    /// Check a multisig setup: Add this wallet, or the sheet's hold, was sent to the session.
    pub(crate) adding_wallet: Waiting,
    /// Check a multisig setup: the wallet the session held back for its confirmation sheet.
    pub(crate) sheet: Option<faraday_present::confirm::WalletConfirm>,
    /// Check a multisig setup: the file the Setup card's pick asked for, whose answer is waited
    /// for.
    pub(crate) setup_taking: Waiting,
    /// The name of that file, which names the setup it gives.
    pub(crate) setup_name: Option<Text>,
}

impl Flow {
    /// The words Practice's sample gives My seed makes my wallet's Seed card: the first words
    /// sample not loaded, offered while the card shows its ways in (`main`'s
    /// `seed_sample_shown`). A lookup.
    pub(crate) fn sample_words(&self, view: &faraday_kernel::View<'_>) -> Option<&'static str> {
        if !self.begun || self.for_check || self.open != step::SEED || self.typing {
            return None;
        }
        let words = faraday_forms::Form::Words.code();
        let (text, _) = view.mode.samples?.next_text(view.session.keys(), 0, |t| {
            t.form == words && t.plain.is_some()
        })?;
        text.parts.first().copied()
    }

    pub(crate) fn new(keys: Keys, for_check: bool) -> Flow {
        Flow {
            begun: true,
            open: if for_check { step::SETUP } else { step::SEED },
            for_check,
            setup: None,
            setup_scan: false,
            ways: ways::State::new(),
            typing: false,
            parts: Parts::held(),
            clash: None,
            correction: Correction::new(),
            string_check: Checking::new(),
            shares: false,
            scanning: false,
            words: SecretText::new(),
            typed: false,
            adding: false,
            pass: pass::State::pair(pass::Kind::Bip39, pass::Where::SeedCheck).waiting_for_eye(),
            problem: None,
            keys,
            keeping: Waiting::default(),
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
            compare: None,
            comparing: Waiting::default(),
            taking: Waiting::default(),
            filing: Waiting::default(),
            setup_taking: Waiting::default(),
            setup_name: None,
            checking: false,
            seed_answer: None,
            adding_wallet: Waiting::default(),
            sheet: None,
        }
    }

    /// No flow yet: the feature before its page is opened.
    pub(crate) fn idle(keys: Keys) -> Flow {
        Flow {
            begun: false,
            ..Flow::new(keys, false)
        }
    }

    /// The flow ends: the words, the passphrase and the key go.
    pub(crate) fn end(&mut self) {
        AtLock::at_lock(self);
    }

    /// The shares, strings and parts in, and the line being typed, go: every way into the Seed
    /// card but the parts' own starts clean.
    pub(crate) fn drop_waiting(&mut self) {
        self.parts.clear();
        self.clash = None;
        self.correction = Correction::new();
        self.string_check = Checking::new();
        self.ways.take_unreadable(false);
        self.shares = false;
        AtLock::at_lock(self.ways.field_mut());
    }

    /// The Seed card shows a form whose parts are typed one at a time.
    pub(crate) fn takes_parts(&self) -> bool {
        self.typing && faraday_ways_in::Parts::takes(self.ways.form())
    }

    /// Whether the form typed one part at a time is codex32's, which corrects a string and checks
    /// one.
    pub(crate) fn takes_strings(&self) -> bool {
        self.takes_parts() && self.ways.form() == Form::Codex32
    }

    /// Whether a correction is shown that Continue, and a keyboard's Enter, takes a step on: never
    /// the step that takes boxes no one read, which its own button does alone.
    pub(crate) fn correction_goes_on(&self) -> bool {
        match self.correction.step() {
            Some(Fix::Caution | Fix::Repairs) => true,
            // The last page's ways on are its own buttons: how the string came to be wrong.
            Some(Fix::Pairs) => self.correction.page().is_some_and(|(at, of)| at + 1 < of),
            _ => false,
        }
    }

    /// What the seed read carries where a string of it came by a correction.
    pub(crate) fn mark(&self) -> Option<Mark> {
        self.facts.and_then(|x| x.mark)
    }

    /// Whether the Seed card shows the Krux code form: its two ways to a code, and nothing typed.
    pub(crate) fn reads_krux(&self) -> bool {
        self.typing && self.ways.form() == Form::Krux
    }

    /// Whether the Seed card shows the word grid.
    pub(crate) fn types_words(&self) -> bool {
        self.typing && self.ways.form() == Form::Words
    }

    /// The flow's first card: Check a multisig setup's Setup card, else the Seed card.
    pub(crate) fn first(&self) -> u8 {
        if self.for_check {
            step::SETUP
        } else {
            step::SEED
        }
    }

    /// The cards the flow has, in the order a person meets them. Check a multisig setup's: the
    /// Setup card and the Result, then Check a seed against it's Seed and Passphrase questions
    /// while it is under way or answered; My seed makes my wallet's: the Seed card to the Result.
    pub(crate) fn order(&self) -> Vec<u8> {
        if self.for_check {
            let mut v = vec![step::SETUP, step::RESULT];
            if self.checking || self.seed_answer.is_some() {
                v.extend([step::SEED, step::PASSPHRASE]);
            }
            v
        } else {
            (step::SEED..=step::RESULT)
                .filter(|&k| !(k == step::PASSPHRASE && self.no_passphrase_card()))
                .collect()
        }
    }

    /// A key read with nothing to take a passphrase from, a loaded key or a codex32 set's, has no
    /// Passphrase card to go through (`main`'s `no_pass`).
    fn no_passphrase_card(&self) -> bool {
        self.facts.is_some() && !self.typed && !self.shares
    }

    /// The session's key the check reads, where the seed is a key loaded here.
    pub(crate) fn loaded_key(&self) -> Option<KeyId> {
        self.facts.and_then(|x| x.loaded)
    }

    /// Where card `k` stands in [`Flow::order`].
    pub(crate) fn place(&self, k: u8) -> Option<usize> {
        self.order().iter().position(|&o| o == k)
    }

    /// The card open, within the flow's own cards.
    pub(crate) fn open_card(&self) -> u8 {
        if self.place(self.open).is_some() {
            self.open
        } else {
            self.first()
        }
    }

    /// Whether card `k` has its answer.
    pub(crate) fn answered(&self, k: u8) -> bool {
        match k {
            step::SETUP => self.setup.is_some(),
            step::SEED => self.typed || self.shares || self.facts.is_some(),
            step::PASSPHRASE => self.facts.is_some(),
            step::ACCOUNT => self.picked.is_some(),
            _ if self.for_check => self.setup.is_some(),
            _ => self.made.is_some(),
        }
    }

    /// Whether card `k` can be opened: the one before it is filled.
    pub(crate) fn reaches(&self, k: u8) -> bool {
        match k {
            step::SETUP => true,
            step::SEED => !self.for_check || self.setup.is_some(),
            step::PASSPHRASE => self.answered(step::SEED),
            step::ACCOUNT => self.facts.is_some(),
            _ if self.for_check => self.setup.is_some(),
            _ => self.made.is_some(),
        }
    }

    /// The wallet of the setup as it is loaded here, if it is: the same policy, or the same keys
    /// in the same template, never the 8-character checksum alone, which another setup can share
    /// (`main`'s `placed`). A lookup over the session's wallets.
    pub(crate) fn loaded<'v>(
        &self,
        view: &'v faraday_kernel::View<'_>,
    ) -> Option<&'v faraday_kernel::session::WalletView> {
        let policy = &self.setup.as_ref()?.policy;
        let keys = |p: &faraday_bip::policy::WalletPolicy| {
            let mut v: Vec<[u8; 78]> = p.keys().iter().map(|k| k.xpub().encode()).collect();
            v.sort();
            v
        };
        let ours = keys(policy);
        view.session.wallets().iter().find(|w| {
            w.policy == *policy
                || (w.policy.template() == policy.template() && keys(&w.policy) == ours)
        })
    }

    /// The ticks the Result draws: the loaded wallet's own where the setup is a loaded wallet, each
    /// of the setup's keys by the wallet's key that is it; else the setup's own.
    pub(crate) fn shown_ticks(&self, view: &faraday_kernel::View<'_>) -> Vec<bool> {
        let Some(setup) = self.setup.as_ref() else {
            return Vec::new();
        };
        let Some(w) = self.loaded(view) else {
            return setup.ticks.clone();
        };
        setup
            .policy
            .keys()
            .iter()
            .map(|k| {
                w.policy
                    .keys()
                    .iter()
                    .position(|mine| mine == k)
                    .is_some_and(|j| w.ticked(j))
            })
            .collect()
    }

    /// The language the typed words are in.
    pub(crate) fn language(&self) -> Language {
        self.ways.grid().language()
    }
}

/// Words typed into the Seed card, the passphrase pair and the key the check holds.
impl AtLock for Flow {
    fn holds(&self) -> Holds {
        Holds {
            kept: self.keys.check_facts().is_some(),
            typed: !self.words.is_empty()
                || self.pass.holds_any()
                || AtLock::holds(&self.ways).typed
                || self.parts.holds_any()
                || self.clash.is_some()
                || self.correction.is_open()
                || self.string_check.sheet().is_some()
                || self.compare.as_ref().is_some_and(|c| !c.field.is_empty()),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// The passphrase's eye closes and the word grid's secrets leave the screen; what was typed
    /// stays.
    fn hide(&mut self) {
        AtLock::hide(&mut self.pass);
        AtLock::hide(&mut self.ways);
    }

    fn stick_arrived(&mut self) {
        AtLock::stick_arrived(&mut self.pass);
        AtLock::stick_arrived(&mut self.ways);
        AtLock::stick_arrived(&mut self.correction);
        AtLock::stick_arrived(&mut self.string_check);
    }

    fn at_lock(&mut self) {
        self.keys.check_forget();
        self.keeping.forget();
        self.comparing.forget();
        self.taking.forget();
        self.filing.forget();
        self.setup_taking.forget();
        self.setup_name = None;
        self.compare = None;
        self.words.clear();
        AtLock::at_lock(&mut self.pass);
        AtLock::at_lock(&mut self.ways);
        self.drop_waiting();
        // The flow is over: no card of it stays.
        self.begun = false;
        self.open = step::SEED;
        self.typing = false;
        self.scanning = false;
        self.setup = None;
        self.setup_scan = false;
        self.typed = false;
        self.adding = false;
        self.problem = None;
        self.facts = None;
        self.path_open = false;
        self.path.clear();
        self.path_focus = false;
        self.picked = None;
        self.account = None;
        self.made = None;
        self.plain = false;
        self.code = None;
        self.checking = false;
        self.seed_answer = None;
        self.adding_wallet.forget();
        self.sheet = None;
    }
}
