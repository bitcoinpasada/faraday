//! What Add a key holds: the form and the words typed on it, the parts collected, the passphrase
//! (typed twice where `main` asks it twice) and the last refusal (`main`'s `EntryState`).
//!
//! Every secret is held by a type that wipes: `SecretText`, the grid's entry, the parts, the
//! passphrase field. Nothing here is `Clone`, and the state's `Debug` is not derived.

use faraday_bip::bip39;
use faraday_bip::keys::Fingerprint;
use faraday_forms::Form;
use faraday_kernel::{AtLock, Public, Waiting, WalletId, Wiped, plain_at_lock};
use faraday_keys::Refusal as KeysRefusal;
use faraday_keys::xprv::{HexSeedRefusal, XprvFacts};
use faraday_pass_field as pass;
use faraday_text::secret::SecretText;
use faraday_ways_in::check::Checking;
use faraday_ways_in::correct::{Correction, Step};
use faraday_ways_in::{self as ways, Clash, PartProblem, Parts};

/// Where the key goes once it is added, as far as Add a key itself acts on it (`main`'s `back`).
#[derive(Public, Copy, PartialEq, Eq, Default)]
pub enum Back {
    /// Add a key was opened for itself.
    #[default]
    Nowhere,
    /// Restore's open slot: it takes only a key that fills a slot, and asks the passphrase once.
    Restore,
    /// Spend from a backup: the passphrase is asked once.
    SpendBackup,
    /// Wallets.
    Wallets,
    /// Check a signer: a key that is not the one asked for reads as the wrong seed.
    SignerCheck,
    /// Make a new wallet's single key, backed up as codex32 shares made by hand: the key added
    /// fills that slot.
    Create,
    /// A spend short of one of its wallet's keys (`Begin::wallet`): it takes only a key of that
    /// wallet, and asks the passphrase once.
    Spend,
    /// Add a key on the row of a wallet with one key slot empty: it takes only that slot's key,
    /// asks the passphrase once, and ends on the page it was pressed on.
    EmptySlot,
    /// Child seeds and passwords: the key added stands picked on its Key card.
    ChildSeeds,
    /// A key slot (from 0) of Make a new wallet, whose Scan read a share: the key its set makes
    /// fills that slot.
    CreateSlot(u8),
    /// Any other screen.
    Other,
}

/// How Add a key was begun.
#[derive(Public, PartialEq, Eq)]
pub struct Begin {
    /// Which opener drew the ways in.
    pub opening: ways::Opening,
    /// The fingerprint of the slot the key is meant for: Restore's open slot refuses a key of
    /// another before it loads.
    pub wanted: Option<Fingerprint>,
    /// What Restore's slots take: the key is checked against it before anything loads.
    pub wants: ways::Wants,
    /// The loaded wallet any of whose missing keys the words may give.
    pub wallet: Option<WalletId>,
    /// Where the key goes.
    pub back: Back,
    /// The one codex32 string a backup's round asks for: the codex32 form takes it alone.
    pub string: Option<faraday_kernel::session::WantedString>,
}

impl Begin {
    /// Add a key opened for itself.
    #[must_use]
    pub fn add_a_key() -> Begin {
        Begin {
            opening: ways::Opening::AddAKey,
            wanted: None,
            wants: ways::Wants::Any,
            wallet: None,
            back: Back::Nowhere,
            string: None,
        }
    }

    /// A backup's round after its lock asks for one codex32 string of a key loaded
    /// (`docs/BACKUP-FLOW.md` §15.8): typed on the codex32 form, it brings the person back to it.
    #[must_use]
    pub fn for_string(string: faraday_kernel::session::WantedString) -> Begin {
        Begin {
            back: Back::Other,
            string: Some(string),
            ..Begin::add_a_key()
        }
    }

    /// Check a signer asks for a key by its master fingerprint (`docs/SIGNER-CHECK.md` §12): for
    /// a key that signed (`seed`), its seed, which must make that fingerprint, through the ways
    /// in Load the seed opens; for a key only the fee bump names, any form of the key, as Add a
    /// key takes it. Either way the key that loads brings the person back to the Result.
    #[must_use]
    pub fn for_signer_check(fingerprint: [u8; 4], seed: bool) -> Begin {
        Begin {
            opening: if seed {
                ways::Opening::CheckSigner
            } else {
                ways::Opening::AddAKey
            },
            wanted: seed.then_some(Fingerprint(fingerprint)),
            wants: ways::Wants::Any,
            wallet: None,
            back: Back::SignerCheck,
            string: None,
        }
    }

    /// Spend asks for a key its wallet is short of (`docs/WALLETS.md` §4): any form of the key,
    /// and only a key of `wallet`, the whole of it at its path. The key that loads, or Back,
    /// brings the person back to the same step of the same spend.
    #[must_use]
    pub fn for_spend(wallet: WalletId, policy: &faraday_bip::policy::WalletPolicy) -> Begin {
        Begin {
            opening: ways::Opening::AddAKey,
            wanted: None,
            wants: ways::Wants::wallet(policy),
            wallet: Some(wallet),
            back: Back::Spend,
            string: None,
        }
    }

    /// Add a key on the row of `wallet`, one of whose key slots is empty (`docs/SESSION-PANE.md`
    /// §2): any form of that `slot`'s key, the whole of it at its path, and no other key, another
    /// of the same wallet's included.
    #[must_use]
    pub fn for_empty_slot(
        wallet: WalletId,
        slot: (Fingerprint, faraday_text::Text, faraday_text::Text),
    ) -> Begin {
        Begin {
            wanted: Some(slot.0),
            wants: ways::Wants::Described(vec![ways::SlotKey::of(slot)]),
            wallet: Some(wallet),
            back: Back::EmptySlot,
            ..Begin::add_a_key()
        }
    }
}

/// What the codex32 form's strings make in place of loading the key (`docs/CODEX32.md` §8.1,
/// §8.2), once `k` of them are typed.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum More {
    /// **Make the rest**: every string of the set not typed.
    Rest,
    /// **Add a share**: one more string, at an index asked for.
    Share,
}

/// The last refusal, as a typed value; `present` words it (A30).
pub(crate) enum Problem {
    /// Restore's slot does not take the key.
    Slot(ways::SlotRefusal),
    /// The key is none of the wallet's whose spend is short of one: its fingerprint and the
    /// wallet's name.
    NotOfWallet {
        got: Fingerprint,
        wallet: faraday_text::Text,
    },
    /// The key is not the one the slot names.
    WrongKey {
        wanted: Fingerprint,
        got: Fingerprint,
    },
    /// The word in this place is on no word of the list at this place.
    NotInList { at: u16, language: u8 },
    /// A box of the words is empty, with a word after it: its place.
    EmptyBox(u16),
    /// The words are not a mnemonic: a count, a checksum.
    Mnemonic(bip39::Error),
    /// What was typed is no part of the key.
    Part(PartProblem),
    /// A hex seed that is not one.
    Hex(HexSeedRefusal),
    /// It is not the string a backup's round asked for, or was not kept.
    Unwanted(crate::wanted::Unwanted),
    /// The session refused the key.
    Keys(KeysRefusal),
    /// The passphrase field refused the key just typed.
    Pass(pass::Refused),
    /// Words pasted that are not a key's count: how many there were.
    PastedCount(usize),
    /// Words on the Electrum form that are no Electrum seed Faraday reads: a pre-2.0 seed, a 2FA
    /// seed, or none (`docs/KEY-FORMS.md` §8.1).
    Electrum(faraday_bip::electrum::Error),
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

/// Add a key's state.
#[derive(AtLock)]
pub struct State {
    #[lock(typed)]
    pub(crate) ways: ways::State,
    #[lock(public)]
    pub(crate) begun: Begin,
    #[lock(typed)]
    pub(crate) pass: pass::State,
    /// Typing goes to the passphrase rather than the words.
    #[lock(session)]
    pub(crate) on_passphrase: bool,
    /// A press on the grid has put the caret there, so the grid is drawn focused though empty.
    #[lock(session)]
    pub(crate) grid_pressed: bool,
    /// What the line on the xprv form says of itself, read as it is typed (`docs/KEY-FORMS.md`
    /// §6.1): public, and gone with the line.
    #[lock(session)]
    pub(crate) xprv: Option<XprvRead>,
    #[lock(typed)]
    pub(crate) parts: Wiped<Parts>,
    #[lock(typed)]
    pub(crate) clash: Option<Clash>,
    /// The codex32 form's error correction (`docs/CODEX32.md` §8.4), fresh with the tick off each
    /// time the form opens, and the marks of the strings in that came by it.
    #[lock(typed)]
    pub(crate) correction: Correction,
    /// **Check a string** on the codex32 form (`docs/CODEX32.md` §8.3): off when the form opens.
    #[lock(typed)]
    pub(crate) checking: Checking,
    /// Make the rest or Add a share is pressed: the strings go to the worksheet, not into a key.
    #[lock(session)]
    pub(crate) making: Option<More>,
    /// The strings in all Make the rest starts on, where Make codex32 shares' Scheme card chose it
    /// for shares made by hand (`docs/CODEX32.md` §5.3); 0 where none was.
    #[lock(session)]
    pub(crate) rest_n: u8,
    /// The last string typed was in already, the same.
    #[lock(session)]
    pub(crate) already: bool,
    #[lock(session)]
    pub(crate) problem: Option<Problem>,
    /// The problem is the passphrase field's refusal of the key just typed: it stays until the
    /// next key.
    #[lock(session)]
    pub(crate) refused: bool,
    /// What Use a sample keeps: which sample comes next, and whether the field was typed in.
    #[lock(session)]
    pub(crate) sample: Sample,
    /// The clipboard's answer to Paste words is waited for.
    #[lock(public)]
    pub(crate) paste: Waiting,
    /// The bytes of the file Files gave, while they are asked for.
    #[lock(session)]
    pub(crate) filing: Waiting,
    /// The seed asked of an open vault for Check a signer, while its answer has not come.
    #[lock(public)]
    pub(crate) from_vault: Waiting,
    /// A key is on its way to the session and its answer has not come.
    #[lock(session)]
    pub(crate) adding: bool,
    /// The key on its way is words, which take a seed already loaded as given.
    #[lock(session)]
    pub(crate) as_given: bool,
}

/// Why Add a key takes no code read on another page ([`State::room_for`]).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NoRoom {
    /// A key is being added.
    Adding,
    /// Something typed is held.
    Typed,
}

impl State {
    pub(crate) fn new() -> State {
        State::begin(Begin::add_a_key())
    }

    /// A fresh entry begun as `begun` says.
    pub(crate) fn begin(begun: Begin) -> State {
        let pair = Self::asks_twice(&begun);
        let pass = if pair {
            pass::State::pair(pass::Kind::Bip39, pass::Where::AddKey)
        } else {
            pass::State::new(pass::Kind::Bip39, pass::Where::AddKey)
        };
        State {
            ways: ways::State::new(),
            begun,
            pass: pass.waiting_for_eye(),
            on_passphrase: false,
            grid_pressed: false,
            xprv: None,
            parts: Parts::held(),
            clash: None,
            correction: Correction::new(),
            checking: Checking::new(),
            making: None,
            rest_n: 0,
            already: false,
            problem: None,
            refused: false,
            sample: Sample::default(),
            paste: Waiting::default(),
            filing: Waiting::default(),
            from_vault: Waiting::default(),
            adding: false,
            as_given: false,
        }
    }

    /// Whether the BIP-39 passphrase is typed twice. `main` asked once for every Restore
    /// (`state.rs:89-98`, `EntryState::pair`). Here it is asked once only where the check
    /// refuses the key a typo makes: a wanted fingerprint, a described wallet's slots, or a
    /// slot with no room (a new fingerprint is refused). Where any seed is taken (no check, or a
    /// slot with room) a typo makes another key that loads, so it is asked twice. Check a
    /// signer's seed step names the fingerprint, so a typo is refused there too: once.
    fn asks_twice(b: &Begin) -> bool {
        match b.back {
            Back::Restore | Back::Spend | Back::EmptySlot => {
                !(b.wants.tells_a_typo() || b.wanted.is_some())
            }
            Back::SignerCheck => b.wanted.is_none(),
            Back::Nowhere
            | Back::SpendBackup
            | Back::Wallets
            | Back::Create
            | Back::ChildSeeds
            | Back::CreateSlot(_)
            | Back::Other => true,
        }
    }

    /// Whether the passphrase is asked twice here.
    #[must_use]
    pub fn pair(&self) -> bool {
        Self::asks_twice(&self.begun)
    }

    /// Whether Add a key was opened for itself: for no slot, spend or check.
    #[must_use]
    pub fn for_itself(&self) -> bool {
        self.begun.back == Back::Nowhere
    }

    /// Whether Add a key was begun for Restore's open slot: the key it adds is the slot's.
    #[must_use]
    pub fn for_restore(&self) -> bool {
        self.begun.back == Back::Restore
    }

    /// Whether Add a key was begun for a spend short of a key of its wallet.
    #[must_use]
    pub fn for_spend(&self) -> bool {
        self.begun.back == Back::Spend
    }

    /// Whether Add a key was begun on the row of a wallet with one key slot empty.
    #[must_use]
    pub fn for_empty_slot(&self) -> bool {
        self.begun.back == Back::EmptySlot
    }

    /// Whether Add a key was begun for Spend from a backup: the key it adds goes back there.
    #[must_use]
    pub fn for_spend_backup(&self) -> bool {
        self.begun.back == Back::SpendBackup
    }

    /// Whether Add a key was begun for a key slot of Make a new wallet: the key it adds is the
    /// slot's.
    #[must_use]
    pub fn for_create(&self) -> bool {
        matches!(self.begun.back, Back::Create | Back::CreateSlot(_))
    }

    /// Whether Add a key was begun for the slot of a single key backed up as codex32 shares, which
    /// takes a key made on the worksheet too.
    #[must_use]
    pub fn for_codex32_slot(&self) -> bool {
        self.begun.back == Back::Create
    }

    /// Whether Add a key was begun for Child seeds: the key it adds is picked there.
    #[must_use]
    pub fn for_child_seeds(&self) -> bool {
        self.begun.back == Back::ChildSeeds
    }

    /// Whether a key a stick's file brings in goes back to the flow Add a key was begun for:
    /// Restore, Spend from a backup, Make a new wallet, Child seeds (`main`'s `takes_added_key`) or
    /// the page a wallet's row was pressed on.
    #[must_use]
    pub fn goes_back(&self) -> bool {
        matches!(
            self.begun.back,
            Back::Restore
                | Back::SpendBackup
                | Back::Create
                | Back::CreateSlot(_)
                | Back::ChildSeeds
                | Back::EmptySlot
        )
    }

    /// What Add a key was begun for takes of a key.
    #[must_use]
    pub fn wants(&self) -> &ways::Wants {
        &self.begun.wants
    }

    /// The flow Add a key was begun for waits for no key any more: Add a key is its own again,
    /// what was typed kept.
    pub fn slot_gone(&mut self) {
        if self.for_empty_slot() {
            self.forget_slot(Back::Nowhere);
        } else if self.goes_back() {
            self.begun.back = Back::Nowhere;
        }
    }

    /// The key of a wallet's one empty slot is asked for no more: Add a key takes any key, and
    /// ends where `back` says. A key refused for the slot is dropped with its refusal; anything
    /// else typed is kept (A13), but for a passphrase, which was asked once and is asked twice
    /// now: the key it is of goes with it, never left to load without it.
    pub(crate) fn forget_slot(&mut self, back: Back) {
        let begun = Begin {
            back,
            ..Begin::add_a_key()
        };
        let refused = matches!(
            self.problem,
            Some(Problem::WrongKey { .. } | Problem::NotOfWallet { .. })
        );
        if self.adding {
            // The key on its way was checked: its answer ends the page.
            self.begun = begun;
        } else if refused || self.pass.holds_any() {
            self.reset(begun);
        } else {
            self.begun = begun;
            self.pass = self.empty_pass(self.pass.kind());
        }
    }

    /// The passphrase's field for `kind`, empty, asked as often as the begin asks.
    fn empty_pass(&self, kind: pass::Kind) -> pass::State {
        let field = if self.pair() {
            pass::State::pair(kind, pass::Where::AddKey)
        } else {
            pass::State::new(kind, pass::Where::AddKey)
        };
        field.waiting_for_eye()
    }

    /// The passphrase is asked twice and the two differ: the key waits.
    #[must_use]
    pub fn differs(&self) -> bool {
        self.pair() && self.pass.differ()
    }

    /// The form being typed.
    #[must_use]
    pub fn form(&self) -> Form {
        self.ways.form()
    }

    /// The line of a form typed as text has the keys: a key the root hands the page with no field
    /// to take it (the field was left by Escape, 04 §12.6.7) is not the line's to take.
    #[must_use]
    pub fn line_has_the_keys(&self) -> bool {
        // A correction stands in the line's place: only its re-entry is typed in.
        self.ways.types_in_field()
            && !self.on_passphrase
            && (!self.correction.is_open() || self.correction.step() == Some(Step::Retype))
    }

    /// Whether this form offers to correct a codex32 string: the codex32 form alone.
    pub(crate) fn corrects(&self) -> bool {
        self.form() == Form::Codex32
    }

    /// Whether the form offers to make more of the set the strings in are of: not while a backup's
    /// round asks for one string, which goes to the session.
    pub(crate) fn offers_more(&self) -> bool {
        self.corrects()
            && !self.checking.on()
            && self.wanted_string().is_none()
            && self.parts.offers_more()
    }

    /// What the strings in make now in place of the key: pressed, and `k` of them typed.
    pub(crate) fn makes(&self) -> Option<More> {
        self.making
            .filter(|_| self.corrects() && self.parts.makes_more())
    }

    /// Whether strings that make the key go on now. While more of the set is to be made they wait
    /// for `k` typed: what the open vaults keep makes up a key's strings, not a worksheet's.
    pub(crate) fn goes_on(&self) -> bool {
        self.making.is_none()
            || !self.corrects()
            || !self.parts.offers_more()
            || self.parts.makes_more()
    }

    /// A field of the page has the keys by its own route: the line, the passphrase, or the grid
    /// once something is typed in it or it was pressed. Until then the first key starts the grid.
    #[must_use]
    pub fn a_field_has_the_keys(&self) -> bool {
        // What the correction shows is no field but for its re-entry: the page hands it its keys,
        // though the line it stands in place of holds what was typed.
        if self.correction.is_open() {
            return self.line_has_the_keys();
        }
        self.line_has_the_keys() || self.on_passphrase || self.grid_has_caret()
    }

    /// The words grid has the keys: something is typed in it or a press put the caret there.
    #[must_use]
    pub fn grid_has_caret(&self) -> bool {
        self.typed() || self.grid_pressed
    }

    /// Something typed: the words or the line.
    #[must_use]
    pub fn typed(&self) -> bool {
        match self.form() {
            Form::Words | Form::Electrum => !self.ways.grid().is_empty(),
            _ => !self.line().is_empty(),
        }
    }

    /// What is typed in a form other than words: a share's words, a string, a key, a seed. The
    /// ways-in part's text field holds it.
    pub(crate) fn line(&self) -> &SecretText {
        self.ways.field().secret()
    }

    /// Whether any secret is held: a word, a part, a passphrase, a typed line.
    #[must_use]
    pub fn holds_any(&self) -> bool {
        self.ways.grid().holds_any()
            || self.pass.holds_any()
            || !self.ways.field().is_empty()
            || self.parts.holds_any()
            || self.clash.is_some()
    }

    /// Whether a code read on another page can come in with nothing a person typed lost: a part of
    /// a key made of parts (`part`, its form) beside the parts of that form already in, and any
    /// other code only where nothing is held. What was typed for a slot or a spend since left is
    /// given up as Add a key opens for itself (`Begin`), so it is in nobody's way.
    ///
    /// # Errors
    /// Why it cannot come in.
    pub fn room_for(&self, part: Option<Form>) -> Result<(), NoRoom> {
        if self.adding {
            return Err(NoRoom::Adding);
        }
        let beside = part == Some(self.form()) && self.clash.is_none() && self.line().is_empty();
        if self.for_itself() && self.holds_any() && !beside {
            return Err(NoRoom::Typed);
        }
        Ok(())
    }

    /// A correction of a codex32 string stands in place of the line.
    #[must_use]
    pub fn correcting(&self) -> bool {
        self.correction.is_open()
    }

    /// The parts collected.
    #[must_use]
    pub fn parts(&self) -> &Parts {
        &self.parts
    }

    /// A key is on its way to the session.
    #[must_use]
    pub fn adding(&self) -> bool {
        self.adding
    }

    /// Forgets everything typed and chosen, and begins again as `begun` says. No answer asked for
    /// before is taken after it: the waits' counts go on, so none is given a number twice.
    pub(crate) fn reset(&mut self, begun: Begin) {
        let (paste, filing) = (self.paste.carry(), self.filing.carry());
        let from_vault = self.from_vault.carry();
        *self = State {
            paste,
            filing,
            from_vault,
            ..State::begin(begun)
        };
    }

    /// Shows `form`, held empty: the ways in's grid for it, and a passphrase field of the kind its
    /// passphrase is (Electrum's extension takes what BIP-39's does not, `docs/KEY-FORMS.md`
    /// §8.2), begun empty so nothing typed for one kind is kept for another.
    pub(crate) fn choose_form(&mut self, form: Form) {
        self.ways.choose_form(form);
        let kind = match form.passphrase() {
            faraday_forms::Passphrase::Electrum => pass::Kind::Electrum,
            faraday_forms::Passphrase::Bip39
            | faraday_forms::Passphrase::Slip39
            | faraday_forms::Passphrase::None => pass::Kind::Bip39,
        };
        if self.pass.kind() != kind {
            self.pass = self.empty_pass(kind);
        }
    }

    /// Clears the problem, but the passphrase field's refusal of the key just typed, which stays
    /// until the next key.
    pub(crate) fn clear_problem(&mut self) {
        if !core::mem::take(&mut self.refused) {
            self.problem = None;
        }
    }
}

/// What Use a sample keeps beside the field it fills (`docs/MODES.md` §6): public, and gone with
/// the step's state, so a step left and opened again starts with the aid.
#[derive(Default)]
pub(crate) struct Sample {
    /// The person typed in the words or parts field this visit: the aid is gone for it.
    pub(crate) typed: bool,
    /// Where the next press looks first among the words samples, for each word count chosen.
    pub(crate) next_words: [u8; 5],
    /// Where the next press looks first among the sets of a form of parts.
    pub(crate) next_set: u8,
    /// The sample whose parts are being collected: its place among the samples given.
    pub(crate) begun: Option<u8>,
}

/// What a line on the xprv form says of itself (`faraday_keys::xprv::facts`).
pub(crate) struct XprvRead(pub(crate) XprvFacts);

plain_at_lock!(Problem, XprvRead, Sample, More);
