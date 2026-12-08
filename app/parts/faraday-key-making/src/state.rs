//! The part's state: the entries as they come in, the words made, the passphrase pair and the
//! quiz (`main`'s `keygen::KeyGen`, the making half). Every field that holds a secret wipes on
//! drop; `AtLock` wipes them all at a lock.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_entropy::{
    CardDraws, CoinFlips, DeviceRandom, DiceProcedure, DiceRolls, RawHex, Source, Strength,
    Warnings,
};
use faraday_kernel::{AtLock, Holds, Public};
use faraday_pass_field::Kind;
use faraday_text::secret::SecretText;

use crate::quiz::{Quiz, QuizState};
use crate::way::Way;

/// The word counts on offer, in the order the Length card lists them.
pub const COUNTS: [u8; 5] = faraday_entropy::WORD_COUNTS;

/// The last thing worth saying about an entry; the owner words it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Note {
    /// A die has six faces: another number was typed.
    DieHasSix,
    /// Every entry needed is in.
    NoMoreNeeded,
    /// The card was drawn already.
    CardAlreadyDrawn,
    /// Done pressed with entries still to come: how many are in and how many are needed.
    EntryCount {
        /// The entries that are in.
        have: usize,
        /// The entries that are needed.
        need: usize,
    },
    /// This device's generator gave nothing (the session has no randomness yet).
    NoRandomness,
}

/// A key being made: the entries, the words, the passphrase pair and the quiz.
pub struct State {
    words: usize,
    way: Way,
    dice: DiceRolls,
    coins: CoinFlips,
    cards: CardDraws,
    hex: RawHex,
    device: DeviceRandom,
    /// The generator was asked and has not answered.
    device_asked: bool,
    /// A card's rank, picked before its suit.
    rank: Option<u8>,
    mnemonic: Option<Mnemonic>,
    shown: bool,
    quiz: Option<Quiz>,
    skip_ask: bool,
    skipped: bool,
    /// The passphrase and its repeat, when the key asks one.
    pass: faraday_pass_field::State,
    asks_passphrase: bool,
    locked: bool,
    note: Option<Note>,
}

impl State {
    /// A fresh making. `asks_passphrase`: the Key card has the two passphrase fields, as for a
    /// key made for a wallet's slot; a key made on its own has none (`main`'s `asks_passphrase`).
    pub fn new(asks_passphrase: bool, at: faraday_pass_field::Where) -> State {
        State {
            words: 12,
            // Dice that name words: every word checkable by hand as it comes in.
            way: Way::DiceWords,
            dice: DiceRolls::new(),
            coins: CoinFlips::new(),
            cards: CardDraws::new(),
            hex: RawHex::new(),
            device: DeviceRandom::new(),
            device_asked: false,
            rank: None,
            mnemonic: None,
            shown: false,
            quiz: None,
            skip_ask: false,
            skipped: false,
            pass: faraday_pass_field::State::pair(Kind::Bip39, at).waiting_for_eye(),
            asks_passphrase,
            locked: false,
            note: None,
        }
    }

    // ----- what the owner reads -----

    /// How many words the key will have.
    pub fn words(&self) -> usize {
        self.words
    }

    /// The option chosen on the Randomness card.
    pub fn way(&self) -> Way {
        self.way
    }

    /// The source being entered.
    pub fn source(&self) -> Source {
        self.way.source()
    }

    /// The procedure the rolls follow.
    pub fn procedure(&self) -> DiceProcedure {
        self.way.procedure()
    }

    /// Dice are read as flips.
    pub(crate) fn by_die(&self) -> bool {
        self.way == Way::DiceFlips
    }

    /// The strength the word count names.
    pub fn strength(&self) -> Strength {
        Strength::for_words(self.words).unwrap_or(Strength::Bits256)
    }

    /// The last thing worth saying.
    pub fn note(&self) -> Option<Note> {
        self.note
    }

    /// The words are made.
    pub fn made(&self) -> bool {
        self.mnemonic.is_some()
    }

    /// The words are on screen.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// The key is added: nothing about it changes after this.
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// The Key card has the two passphrase fields.
    pub fn asks_passphrase(&self) -> bool {
        self.asks_passphrase
    }

    /// The passphrase pair.
    pub fn pass(&self) -> &faraday_pass_field::State {
        &self.pass
    }

    /// The passphrase pair, to route a message to it.
    pub fn pass_mut(&mut self) -> &mut faraday_pass_field::State {
        &mut self.pass
    }

    /// The quiz, once begun.
    pub fn quiz(&self) -> Option<&Quiz> {
        self.quiz.as_ref()
    }

    /// The person was asked to skip the quiz; a second press skips it.
    pub fn skip_asked(&self) -> bool {
        self.skip_ask
    }

    /// The quiz was skipped.
    pub fn skipped(&self) -> bool {
        self.skipped
    }

    /// The words were checked by the quiz or the person said twice to go without it.
    pub fn backed_up(&self) -> bool {
        self.skipped
            || self
                .quiz
                .as_ref()
                .is_some_and(|q| q.state() == QuizState::Passed)
    }

    /// This device's generator was asked for bytes and has not answered.
    pub fn device_asked(&self) -> bool {
        self.device_asked
    }

    /// The word the words made name at `place`, for the Words card and the quiz.
    pub fn word(&self, place: usize) -> Option<&'static str> {
        let m = self.mnemonic.as_ref()?;
        m.indices().get(place).map(|&i| m.language().word(i))
    }

    /// The words made, as indices; the owner draws them and never copies them.
    pub fn indices(&self) -> Option<&[u16]> {
        self.mnemonic.as_ref().map(Mnemonic::indices)
    }

    /// The words made, space-separated, in a wiping text, for the session to load.
    pub fn phrase(&self) -> Option<SecretText> {
        let m = self.mnemonic.as_ref()?;
        let mut text = SecretText::new();
        for (k, &i) in m.indices().iter().enumerate() {
            if k > 0 {
                text.push(' ');
            }
            text.push_str(Language::English.word(i));
        }
        Some(text)
    }

    /// Whether anything of the key is entered, which a Cancel would discard: entries, the words
    /// made or a passphrase.
    pub fn entered_any(&self) -> bool {
        !self.dice.is_empty()
            || !self.coins.is_empty()
            || !self.cards.is_empty()
            || !self.hex.is_empty()
            || self.device.is_enough(self.strength())
            || self.mnemonic.is_some()
            || self.pass.holds_any()
    }

    // ----- the entries -----

    /// The rolls the last word takes under direct selection, and how many of their bits the key
    /// drops: `last_bits` kept, rolled two bits a face.
    fn last_bits(&self) -> usize {
        11 - self.words / 3
    }

    /// Rolls the chosen dice procedure takes. Direct selection stops as soon as the key's bits
    /// are in: six rolls for every word but the last, and for the last only the faces that cover
    /// its kept high bits (4 at 12 words, 2 at 24). The rest of that word would be replaced by
    /// the checksum, so it is not rolled.
    pub fn dice_needed(&self) -> usize {
        let p = self.procedure();
        if p.direct() {
            faraday_entropy::DICE_WORD_ROLLS * (self.words - 1) + self.last_bits().div_ceil(2)
        } else {
            p.needed(self.strength())
        }
    }

    /// Entries in and entries needed for the source.
    pub fn progress(&self) -> (usize, usize) {
        let s = self.strength();
        match self.source() {
            Source::Dice if self.by_die() => (self.coins.len(), CoinFlips::needed(s)),
            Source::Dice => (self.dice.len(), self.dice_needed()),
            Source::Coins => (self.coins.len(), CoinFlips::needed(s)),
            Source::Cards => (self.cards.len(), CardDraws::needed(s)),
            Source::Hex => (self.hex.len(), s.hex_digits()),
            Source::Device => (usize::from(self.device.is_enough(s)), 1),
            Source::SeedXor | Source::Camera | Source::Mix => (0, 1),
        }
    }

    /// Whether the source has what the strength needs.
    pub fn ready(&self) -> bool {
        let (have, need) = self.progress();
        match self.source() {
            Source::Hex => have == need,
            _ => have >= need,
        }
    }

    /// The cautions on the entries.
    pub fn warnings(&self) -> Warnings {
        let s = self.strength();
        match self.source() {
            Source::Dice if self.by_die() => self.coins.warnings(s),
            Source::Dice => Warnings {
                too_few: !self.ready(),
                ..self.dice.warnings_under(s, self.procedure())
            },
            Source::Coins => self.coins.warnings(s),
            Source::Cards => self.cards.warnings(s),
            Source::Hex | Source::Device | Source::SeedXor | Source::Camera | Source::Mix => {
                Warnings {
                    too_few: !self.ready(),
                    ..Warnings::default()
                }
            }
        }
    }

    /// Chooses an option, forgetting what was entered.
    pub fn choose(&mut self, way: Way) {
        self.way = way;
        self.clear_entries();
    }

    /// Chooses the word count, forgetting what was entered. A count not on offer is left out.
    pub fn set_words(&mut self, words: usize) {
        if !COUNTS.iter().any(|&c| usize::from(c) == words) || words == self.words {
            return;
        }
        self.words = words;
        self.clear_entries();
    }

    /// Forgets every entry and the words made.
    pub fn clear_entries(&mut self) {
        self.dice.clear();
        self.coins.clear();
        self.cards.clear();
        self.hex.clear();
        self.device.clear();
        self.device_asked = false;
        self.rank = None;
        self.mnemonic = None;
        self.shown = false;
        self.quiz = None;
        self.skip_ask = false;
        self.skipped = false;
        self.note = None;
    }

    /// Drops the words made and what stands on them: the entries they came from changed.
    fn forget_made(&mut self) {
        self.mnemonic = None;
        self.shown = false;
        self.quiz = None;
        self.skip_ask = false;
        self.skipped = false;
    }

    /// Forgets the entries of the source being entered.
    pub fn clear_active(&mut self) {
        self.forget_made();
        match self.source() {
            Source::Dice if self.by_die() => self.coins.clear(),
            Source::Dice => self.dice.clear(),
            Source::Coins => self.coins.clear(),
            Source::Cards => self.cards.clear(),
            Source::Hex => self.hex.clear(),
            Source::Device => {
                self.device.clear();
                self.device_asked = false;
            }
            Source::SeedXor | Source::Camera | Source::Mix => {}
        }
        self.rank = None;
        self.note = None;
    }

    /// Takes back the last entry.
    pub fn undo(&mut self) {
        if self.rank.take().is_some() {
            return;
        }
        self.forget_made();
        match self.source() {
            Source::Dice if self.by_die() => {
                self.coins.pop();
            }
            Source::Dice => {
                self.dice.pop();
            }
            Source::Coins => {
                self.coins.pop();
            }
            Source::Cards => {
                self.cards.pop();
            }
            Source::Hex => {
                self.hex.pop();
            }
            Source::Device | Source::SeedXor | Source::Camera | Source::Mix => {}
        }
        self.note = None;
    }

    /// A roll of 1 to 6. In Dice's Flip mode this is read as a flip, as Coins reads a die.
    pub fn roll(&mut self, face: u8) {
        if self.source() != Source::Dice || self.mnemonic.is_some() {
            return;
        }
        if self.by_die() {
            self.die_flip(face);
            return;
        }
        let (have, need) = self.progress();
        if have >= need {
            return;
        }
        let taken = self.dice.push_under(face, self.procedure());
        // Direct selection's 5 or 6 in a word's first five rolls is rolled again; under the
        // other procedures a 6 is a face of the die.
        self.note = (!taken && !self.procedure().direct()).then_some(Note::DieHasSix);
    }

    /// A flip: heads or tails.
    pub fn flip(&mut self, heads: bool) {
        if !self.flip_active() || self.mnemonic.is_some() {
            return;
        }
        self.note = None;
        let (have, need) = self.progress();
        if have < need {
            self.coins.push(heads);
        }
    }

    /// A die's face read as a flip: 1, 2 or 3 is tails (0), 4, 5 or 6 heads (1).
    pub fn die_flip(&mut self, face: u8) {
        if !self.flip_active() || self.mnemonic.is_some() {
            return;
        }
        if !(1..=6).contains(&face) {
            self.note = Some(Note::DieHasSix);
            return;
        }
        self.note = None;
        let (have, need) = self.progress();
        if have < need {
            self.coins.push(face >= 4);
        }
    }

    /// Whether a press lands in the flip accumulator: Coins, or Dice in its Flip mode.
    fn flip_active(&self) -> bool {
        matches!(self.source(), Source::Coins) || self.by_die()
    }

    /// Whether the box takes `c`: a die's face for dice or for flips read from a die, H, T, 1
    /// or 0 for coin flips.
    pub fn typable(&self, c: char) -> bool {
        match self.source() {
            Source::Dice => ('1'..='6').contains(&c),
            Source::Coins => matches!(c, '0' | '1' | 'h' | 'H' | 't' | 'T'),
            Source::Hex => c.is_ascii_hexdigit(),
            Source::Cards | Source::Device | Source::SeedXor | Source::Camera | Source::Mix => {
                false
            }
        }
    }

    /// A character typed into the box, taken at once as the entry it names. One the source does
    /// not take is left out.
    pub fn type_char(&mut self, c: char) {
        if !self.typable(c) {
            return;
        }
        let (have, need) = self.progress();
        if have >= need {
            self.note = Some(Note::NoMoreNeeded);
            return;
        }
        match (self.source(), c) {
            (Source::Dice, _) => self.roll(c as u8 - b'0'),
            (Source::Hex, _) => self.hex_digit(c),
            (_, '1' | 'h' | 'H') => self.flip(true),
            _ => self.flip(false),
        }
    }

    /// A card's rank, then its suit, makes a draw.
    pub fn card(&mut self, rank: Option<u8>, suit: Option<u8>) {
        if self.source() != Source::Cards || self.mnemonic.is_some() {
            return;
        }
        if let Some(r) = rank {
            self.rank = Some(r);
        }
        if let (Some(r), Some(s)) = (self.rank, suit) {
            let (have, need) = self.progress();
            if have >= need {
                return;
            }
            self.note = match faraday_entropy::card_index(r, s) {
                Some(i) if self.cards.push(i) => None,
                Some(_) => Some(Note::CardAlreadyDrawn),
                None => None,
            };
            self.rank = None;
        }
    }

    /// A card's rank picked, waiting for its suit.
    pub fn rank(&self) -> Option<u8> {
        self.rank
    }

    /// A hex digit.
    pub fn hex_digit(&mut self, c: char) {
        let (have, need) = self.progress();
        if self.source() == Source::Hex && have < need && self.mnemonic.is_none() {
            self.hex.push(c.to_ascii_lowercase());
        }
    }

    /// A press asks the generator for its bytes: true when the ask is to be made (the source is
    /// the generator, the words are not made and no ask is open). The answer is awaited.
    pub(crate) fn asks_device(&mut self) -> bool {
        if self.source() != Source::Device || self.mnemonic.is_some() || self.device_asked {
            return false;
        }
        self.device_asked = true;
        self.device.clear();
        self.note = None;
        true
    }

    /// This device's generator answered with 32 bytes, asked for by a press.
    pub(crate) fn device_answered(&mut self, bytes: &[u8; 32]) {
        if !self.device_asked {
            return;
        }
        self.device_asked = false;
        self.device.set(bytes);
    }

    /// The generator had nothing to give.
    pub(crate) fn device_refused(&mut self) {
        self.device_asked = false;
        self.note = Some(Note::NoRandomness);
    }

    /// Done with the entries: makes the words. True when they were made. Entries still to come
    /// make nothing and say how many are in.
    pub fn finish(&mut self) -> bool {
        if self.mnemonic.is_some() {
            return true;
        }
        if !self.ready() {
            let (have, need) = self.progress();
            self.note = Some(Note::EntryCount { have, need });
            return false;
        }
        self.note = None;
        let strength = self.strength();
        let entropy = match self.source() {
            Source::Dice if self.by_die() => self.coins.entropy(strength),
            Source::Dice => self.dice_entropy(strength),
            Source::Coins => self.coins.entropy(strength),
            Source::Cards => self.cards.entropy(strength),
            Source::Hex => self.hex.entropy(),
            Source::Device => self.device.entropy(strength),
            // The camera and a mix are open work; Seed XOR loads a key that already existed.
            Source::SeedXor | Source::Camera | Source::Mix => return false,
        };
        match entropy {
            Ok(e) => match faraday_keys::words::from_entropy(Language::English, e.as_bytes()) {
                Ok(m) => {
                    self.mnemonic = Some(m);
                    true
                }
                Err(_) => false,
            },
            Err(_) => false,
        }
    }

    /// The dice's entropy under the chosen procedure. Direct selection's last word, rolled only
    /// as far as its kept bits, is filled out with faces that stand for zero bits, which the
    /// checksum replaces.
    fn dice_entropy(
        &self,
        strength: Strength,
    ) -> Result<faraday_entropy::RawEntropy, faraday_entropy::Error> {
        let p = self.procedure();
        if !p.direct() || self.dice.len() < self.dice_needed() {
            return self.dice.entropy_under(strength, p);
        }
        let mut full = DiceRolls::new();
        for &r in self.dice.rolls() {
            full.push(r);
        }
        while full.len() < p.needed(strength) {
            full.push(1);
        }
        full.entropy_under(strength, p)
    }

    // ----- the words -----

    /// Shows or hides the words made.
    pub fn show(&mut self, on: bool) {
        self.shown = on && self.mnemonic.is_some();
    }

    /// The key was added to the session: nothing about it changes after this, and the passphrase
    /// typed is wiped (`main`'s `keygen_lock`).
    pub fn lock(&mut self) {
        self.locked = true;
        AtLock::at_lock(&mut self.pass);
        self.note = None;
    }

    // ----- the quiz -----

    /// Begins the quiz over the words made, in an order `fresh` (session randomness) shuffles.
    pub fn begin_quiz(&mut self, fresh: &[u8]) {
        let Some(m) = self.mnemonic.as_ref() else {
            return;
        };
        self.quiz = Some(Quiz::new(m.indices(), m.language(), Quiz::seed(fresh)));
        self.skip_ask = false;
        self.note = None;
    }

    /// The session had no randomness for the quiz's order: no quiz begins, and the note says so.
    pub fn quiz_unseeded(&mut self) {
        self.note = Some(Note::NoRandomness);
    }

    /// Checks a choice of the quiz.
    pub fn quiz_pick(&mut self, slot: usize) {
        if let Some(q) = self.quiz.as_mut() {
            q.pick(slot);
        }
    }

    /// Answers the quiz with the choice checked.
    pub fn quiz_confirm(&mut self) -> bool {
        let (Some(q), Some(m)) = (self.quiz.as_mut(), self.mnemonic.as_ref()) else {
            return false;
        };
        q.confirm(m.indices(), m.language())
    }

    /// Asks the word again after a wrong answer.
    pub fn quiz_retry(&mut self) {
        if let (Some(q), Some(m)) = (self.quiz.as_mut(), self.mnemonic.as_ref()) {
            q.retry(m.indices(), m.language());
        }
    }

    /// Skip: the first press asks, the second skips the quiz.
    pub fn skip(&mut self) {
        if self.quiz.is_none() {
            return;
        }
        if self.skip_ask {
            self.skipped = true;
        } else {
            self.skip_ask = true;
        }
    }

    /// Takes back a Skip asked.
    pub fn skip_not(&mut self) {
        self.skip_ask = false;
    }
}

impl AtLock for State {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.entered_any(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// The words and the passphrase's eye come off the screen; what was entered stays.
    fn hide(&mut self) {
        self.shown = false;
        AtLock::hide(&mut self.pass);
    }

    fn stick_arrived(&mut self) {
        AtLock::stick_arrived(&mut self.pass);
    }

    /// Every entry, the words, the quiz and the passphrase are wiped.
    fn at_lock(&mut self) {
        self.clear_entries();
        self.locked = false;
        AtLock::at_lock(&mut self.pass);
    }
}
