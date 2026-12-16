//! The part's state: the entries as they come in, the words made, the passphrase pair and the
//! quiz (`main`'s `keygen::KeyGen`, the making half). Every field that holds a secret wipes on
//! drop; `AtLock` wipes them all at a lock.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_entropy::{
    CardDraws, CoinFlips, DeviceRandom, DiceProcedure, DiceRolls, MIN_MIX, Mixed, RawHex, Source,
    Strength, Warnings,
};
use faraday_kernel::{AtLock, Holds, Public};
use faraday_pass_field::Kind;
use faraday_text::secret::SecretText;

use crate::quiz::{Quiz, QuizState, WordList};
use crate::shares::{SHARE_COUNTS, Sharing};
use crate::way::{MEMBERS, Way};

/// The word counts on offer, in the order the Length card lists them.
pub const COUNTS: [u8; 5] = faraday_entropy::WORD_COUNTS;

/// The counts a slot's card offers, 12 words and 24 (F282): Make a new wallet's Keys card.
pub const CARD_COUNTS: [u8; 2] = [12, 24];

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
    /// A mix takes two sources or more.
    MixNeedsTwo,
    /// A mix takes dice or this device among its sources: coins and cards alone are only as
    /// strong as the best of them (F158).
    MixNeedsDiceOrDevice,
}

/// What [`State::finish_entry`] did.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Finished {
    /// The entries are not all in: nothing was made.
    Short,
    /// A mix took the source's commitment and the next source is entered.
    Next,
    /// The words are made.
    Made,
    /// The master secret of a key made as shares is in: the owner asks for the split's bytes
    /// ([`crate::deal`]), and the shares are made when they come.
    Deal,
    /// A stick is in: nothing was made.
    Stick,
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
    /// Which of [`MEMBERS`] a mix takes.
    mix: [bool; MEMBERS.len()],
    /// Which of the mix's sources is entered now.
    mix_at: usize,
    /// The commitments the mix has taken, in order.
    mixed: Mixed,
    /// A card's rank, picked before its suit.
    rank: Option<u8>,
    mnemonic: Option<Mnemonic>,
    shown: bool,
    quiz: Option<Quiz>,
    /// The bytes of a quiz's order were asked for and have not come: one ask is open at a time, so
    /// a late answer never begins a quiz again.
    order_asked: bool,
    skip_ask: bool,
    skipped: bool,
    /// The passphrase and its repeat, when the key asks one.
    pass: faraday_pass_field::State,
    asks_passphrase: bool,
    locked: bool,
    note: Option<Note>,
    /// Every roll or flip taken, as the face it showed: a die's digit, or H or T for a coin.
    /// Kept in step with the rolls and flips, for the typed box and the working (`working`).
    entered: SecretText,
    /// A 5 or 6 a word's first five rolls took under direct selection, rolled again: shown
    /// struck in the word being made until the next entry.
    rerolled: Option<u8>,
    /// Typed or Buttons, as the person chose; none: the display chooses (`typing_or`).
    typing: Option<bool>,
    /// The word open in the BIP-39 list, by its number: a word of the key, so it is closed with
    /// the words' reveal and wiped at a lock.
    listed: Option<u16>,
    /// Words so far stands open as its own page (the Pi's panel, behind its button).
    words_page: bool,
    /// How many times Words so far's page was opened: each opening starts at its top.
    page_opened: u32,
    /// The key is made as SLIP-39 shares rather than words: the shape of the split, the master
    /// secret and the shares. None for BIP-39 words.
    sharing: Option<Sharing>,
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
            mix: [false; MEMBERS.len()],
            mix_at: 0,
            mixed: Mixed::new(),
            rank: None,
            mnemonic: None,
            shown: false,
            quiz: None,
            order_asked: false,
            skip_ask: false,
            skipped: false,
            pass: faraday_pass_field::State::pair(Kind::Bip39, at).waiting_for_eye(),
            asks_passphrase,
            locked: false,
            note: None,
            entered: SecretText::new(),
            rerolled: None,
            typing: None,
            listed: None,
            words_page: false,
            page_opened: 0,
            sharing: None,
        }
    }

    // ----- what the owner reads -----

    /// How many words the key will have.
    pub fn words(&self) -> usize {
        self.words
    }

    /// The key is made as SLIP-39 shares rather than BIP-39 words.
    pub fn shares(&self) -> bool {
        self.sharing.is_some()
    }

    /// Switches between words and SLIP-39 shares, forgetting what was entered. A share's length
    /// starts at its first count, 20 words, 2 of 3; its words are a fixed scheme, so dice are
    /// hashed there, and back on words they name the words again.
    pub fn set_shares(&mut self, on: bool) {
        if on == self.shares() {
            return;
        }
        self.sharing = on.then(Sharing::new);
        self.words = usize::from(self.counts()[0]);
        if on {
            self.way = Way::DiceHashed;
        } else if self.way == Way::DiceHashed {
            self.way = Way::DiceWords;
        }
        self.clear_entries();
    }

    /// The word counts the Length card offers: BIP-39's, or a SLIP-39 share's.
    pub fn counts(&self) -> &'static [u8] {
        if self.shares() {
            &SHARE_COUNTS
        } else {
            &COUNTS
        }
    }

    /// The shares that restore the key and the shares dealt; none for BIP-39 words.
    pub fn split(&self) -> Option<(u8, u8)> {
        self.sharing.as_ref().map(Sharing::shape)
    }

    /// Steps the shares needed (`dealt` false) or dealt, forgetting what was entered.
    pub(crate) fn step_split(&mut self, dealt: bool, by: i8) {
        let moved = self.sharing.as_mut().is_some_and(|s| {
            if dealt {
                s.step_dealt(by)
            } else {
                s.step_needed(by)
            }
        });
        if moved {
            self.clear_entries();
        }
    }

    /// The share on screen and how many there are, once they are dealt.
    pub fn share_at(&self) -> Option<(usize, usize)> {
        let s = self.sharing.as_ref().filter(|s| !s.dealt().is_empty())?;
        Some((s.at(), s.dealt().len()))
    }

    /// The share the quiz is on and how many there are, once they are dealt.
    pub fn share_quizzed(&self) -> Option<(usize, usize)> {
        let s = self.sharing.as_ref().filter(|s| !s.dealt().is_empty())?;
        Some((s.quizzed, s.dealt().len()))
    }

    /// Turns to the share before or after the one on screen, hidden until shown.
    pub(crate) fn turn_share(&mut self, by: i8) {
        if self.sharing.as_mut().is_some_and(|s| s.turn(by)) {
            self.shown = false;
        }
    }

    /// The key the shares restore, once they are dealt. Public.
    pub fn share_fingerprint(&self) -> Option<faraday_bip::keys::Fingerprint> {
        self.sharing.as_ref().and_then(Sharing::fingerprint)
    }

    /// The master secret the shares are of, for the session to load: never lent to a screen.
    pub(crate) fn secret(&self) -> Option<&[u8]> {
        self.sharing.as_ref().and_then(Sharing::secret)
    }

    /// The entries are in and the words, or the secret of the shares, made from them: no entry is
    /// taken until one is taken back.
    fn entries_taken(&self) -> bool {
        self.mnemonic.is_some() || self.secret().is_some()
    }

    /// The bytes the split of the secret takes, when they are to be asked for now: the secret is
    /// in, no share is dealt and no ask is open.
    pub(crate) fn asks_split(&mut self) -> Option<usize> {
        let s = self.sharing.as_mut()?;
        if s.asked || !s.dealt().is_empty() {
            return None;
        }
        let n = s.random_len()?;
        s.asked = true;
        self.note = None;
        Some(n)
    }

    /// Costs what `Sharing::deal` costs. The split's bytes are in: the shares are dealt. Not
    /// taken where none were asked for (the entries changed since).
    pub(crate) fn split_answered(&mut self, c: &faraday_crypto::work::Compute, random: &[u8]) {
        let Some(s) = self.sharing.as_mut().filter(|s| s.asked) else {
            return;
        };
        s.asked = false;
        if !s.deal(c, random) {
            self.note = Some(Note::NoRandomness);
        }
    }

    /// No bytes for the split: nothing is dealt, and the same press asks again.
    pub(crate) fn split_refused(&mut self) {
        if let Some(s) = self.sharing.as_mut().filter(|s| s.asked) {
            s.asked = false;
            self.note = Some(Note::NoRandomness);
        }
    }

    /// The split's bytes are asked for and not in.
    pub fn split_asked(&self) -> bool {
        self.sharing.as_ref().is_some_and(|s| s.asked)
    }

    /// The entries are in and no share is dealt yet: the split had no bytes, and Continue asks for
    /// them again, whatever the source was (a mix's last one is taken by then).
    pub fn split_waits(&self) -> bool {
        self.secret().is_some() && !self.made() && !self.split_asked()
    }

    /// The option chosen on the Randomness card.
    pub fn way(&self) -> Way {
        self.way
    }

    /// The source being entered: the way's, or for a mix the member entered now (the mix itself
    /// before any is picked and once every member is in).
    pub fn source(&self) -> Source {
        match self.way {
            Way::Mix => self
                .mix_list()
                .get(self.mix_at)
                .copied()
                .unwrap_or(Source::Mix),
            way => way.source(),
        }
    }

    /// The way whose pad is drawn: the way chosen, or for a mix the way of the member entered now.
    pub fn pad_way(&self) -> Way {
        match (self.way, self.source()) {
            (Way::Mix, Source::Dice) => Way::DiceHashed,
            (Way::Mix, Source::Coins) => Way::Coins,
            (Way::Mix, Source::Cards) => Way::Cards,
            (Way::Mix, Source::Device) => Way::Device,
            (way, _) => way,
        }
    }

    /// The sources a mix may take, with whether the mix takes each.
    pub fn members(&self) -> impl Iterator<Item = (Source, bool)> + '_ {
        MEMBERS.iter().copied().zip(self.mix)
    }

    /// The dice rolls in.
    pub(crate) fn dice(&self) -> &DiceRolls {
        &self.dice
    }

    /// The flips in.
    pub(crate) fn coins(&self) -> &CoinFlips {
        &self.coins
    }

    /// The cards in.
    pub(crate) fn cards(&self) -> &CardDraws {
        &self.cards
    }

    /// The sources the mix has taken, each with the first bytes of its SHA-256.
    pub(crate) fn mix_commitments(&self) -> Vec<(Source, [u8; 8])> {
        self.mix_list()
            .into_iter()
            .zip(self.mixed.commitments())
            .map(|(source, c)| {
                let mut start = [0u8; 8];
                start.iter_mut().zip(c.iter()).for_each(|(to, b)| *to = *b);
                (source, start)
            })
            .collect()
    }

    /// The sources the mix takes, in order.
    fn mix_list(&self) -> Vec<Source> {
        self.members()
            .filter(|(_, on)| *on)
            .map(|(s, _)| s)
            .collect()
    }

    /// Which source of the mix is entered now, and how many it has: none outside a mix or once
    /// the last is in.
    pub fn mix_place(&self) -> Option<(usize, usize)> {
        let n = self.mix_list().len();
        (self.way == Way::Mix && self.mix_at < n).then_some((self.mix_at + 1, n))
    }

    /// Any entry of the mix is in, or a source of it taken: its members are no longer picked, so
    /// no entry is kept for a source the mix no longer takes.
    pub fn mix_begun(&self) -> bool {
        self.mix_at > 0
            || !self.mixed.is_empty()
            || self.entries_taken()
            || !self.dice.is_empty()
            || !self.coins.is_empty()
            || !self.cards.is_empty()
            || self.rank.is_some()
            || self.device_asked
            || self.device.is_enough(self.strength())
    }

    /// Why the mix cannot be entered yet: it takes two sources or more, dice or this device among
    /// them, each entered to its own full count so the mix holds at least the strength of a
    /// published dice procedure or of the system's generator (F158). None outside a mix.
    pub fn mix_refusal(&self) -> Option<Note> {
        if self.way != Way::Mix {
            return None;
        }
        let list = self.mix_list();
        if list.len() < MIN_MIX {
            Some(Note::MixNeedsTwo)
        } else if !list
            .iter()
            .any(|s| matches!(s, Source::Dice | Source::Device))
        {
            Some(Note::MixNeedsDiceOrDevice)
        } else {
            None
        }
    }

    /// Takes a source of [`MEMBERS`] into the mix or leaves it out, before any is entered.
    pub fn toggle_member(&mut self, place: usize) {
        if self.way != Way::Mix || self.mix_begun() || self.locked {
            return;
        }
        if let Some(on) = self.mix.get_mut(place) {
            *on = !*on;
        }
        self.note = None;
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
        if self.shares() {
            return if self.words == usize::from(SHARE_COUNTS[0]) {
                Strength::Bits128
            } else {
                Strength::Bits256
            };
        }
        Strength::for_words(self.words).unwrap_or(Strength::Bits256)
    }

    /// The last thing worth saying.
    pub fn note(&self) -> Option<Note> {
        self.note
    }

    /// Every roll or flip taken, each as the face it showed: a die's digit, or H or T. Lent only
    /// with the proof that no stick is in.
    pub fn entered(&self, _: faraday_kernel::NoStick<'_>) -> &str {
        self.entered.as_str()
    }

    /// The entries as this part reads them, with no proof: never lent out.
    pub(crate) fn entries(&self) -> &str {
        self.entered.as_str()
    }

    /// Whether any roll or flip is taken; says nothing of what.
    pub fn any_entered(&self) -> bool {
        !self.entered.is_empty()
    }

    /// The entry just taken, as the face it showed. Lent only with the proof that no stick is in.
    pub fn last_entry(&self, _: faraday_kernel::NoStick<'_>) -> Option<&str> {
        let s = self.entered.as_str();
        let at = s.char_indices().last()?.0;
        s.get(at..)
    }

    /// The card drawn last, as its rank and suit.
    pub fn last_card(&self) -> Option<(char, char)> {
        let (r, s) = faraday_entropy::card_parts(*self.cards.cards().last()?);
        Some((
            *faraday_entropy::RANKS.get(usize::from(r))?,
            *faraday_entropy::SUITS.get(usize::from(s))?,
        ))
    }

    /// The hex digit typed last.
    pub fn last_hex(&self) -> Option<char> {
        self.hex.digits().chars().last()
    }

    /// A 5 or 6 a word's first five rolls took, rolled again, until the next entry.
    pub fn rerolled(&self) -> Option<u8> {
        self.rerolled
    }

    /// Typed (true) or Buttons, as the person chose, else `default`: the display's own (Typed on
    /// a large window, Buttons on the Pi's panel).
    pub fn typing_or(&self, default: bool) -> bool {
        self.typing.unwrap_or(default)
    }

    /// Typed or Buttons chosen.
    pub fn set_typing(&mut self, typing: bool) {
        self.typing = Some(typing);
    }

    /// The word open in the BIP-39 list, by its number.
    pub fn listed(&self, _: faraday_kernel::NoStick<'_>) -> Option<u16> {
        self.listed
    }

    /// Opens the BIP-39 list at word `i`, or closes it.
    pub fn list(&mut self, i: Option<u16>) {
        self.listed = i;
    }

    /// Whether Words so far stands open as its own page.
    pub fn words_page(&self) -> bool {
        self.words_page
    }

    /// Which opening of Words so far's page this is.
    pub fn page_opened(&self) -> u32 {
        self.page_opened
    }

    /// Opens Words so far as its own page, or closes it (and the list open over it).
    pub fn set_words_page(&mut self, open: bool) {
        if open && !self.words_page {
            self.page_opened = self.page_opened.wrapping_add(1);
        }
        self.words_page = open;
        if !open {
            self.listed = None;
        }
    }

    /// Whether the words made stay behind Show words on every screen that draws them (Make a new
    /// wallet's Keys card, New key's Key and Words). A key made from entries on the screen (dice,
    /// flips, coins, cards, hex, a mix of those) shows its working and its words with no eye, for
    /// the rolls they come from are drawn; the generator's, and a mix that takes the generator,
    /// are not made from what is drawn, so they hide. The one place to change if the generator's
    /// words are to show too.
    #[must_use]
    pub fn words_behind_eye(&self) -> bool {
        // A share's words come from the split's own randomness too, and one share is shown at a
        // time.
        if self.shares() {
            return true;
        }
        match self.way {
            Way::Device => true,
            Way::Mix => self.members().any(|(s, on)| on && s == Source::Device),
            _ => false,
        }
    }

    /// The words are made, or the shares dealt.
    pub fn made(&self) -> bool {
        self.mnemonic.is_some() || self.share_at().is_some()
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

    /// The quiz, once begun. Its choices are words of the key, so it is lent only with the proof
    /// that no stick is in.
    pub fn quiz(&self, _: faraday_kernel::NoStick<'_>) -> Option<&Quiz> {
        self.quiz.as_ref()
    }

    /// Where the quiz stands, once begun: its state and whether a choice is picked. Says no word.
    pub fn quiz_stands(&self) -> Option<(QuizState, bool)> {
        self.quiz
            .as_ref()
            .map(|q| (q.state(), q.picked().is_some()))
    }

    /// The quiz as a screen may draw it: none while a stick is in (`Facts::no_stick`).
    pub fn quiz_on_screen<'a>(&'a self, view: &faraday_kernel::View<'_>) -> Option<&'a Quiz> {
        let free = view.facts.no_stick()?;
        self.quiz(free)
    }

    /// The person was asked to skip the quiz; a second press skips it.
    pub fn skip_asked(&self) -> bool {
        self.skip_ask
    }

    /// The quiz was skipped.
    pub fn skipped(&self) -> bool {
        self.skipped
    }

    /// The words were checked by the quiz (each share's, for a key made as shares) or the person
    /// said twice to go without it.
    pub fn backed_up(&self) -> bool {
        self.skipped || self.quiz_passed()
    }

    /// The quiz is passed: for a key made as shares, the last share's too.
    pub fn quiz_passed(&self) -> bool {
        let last = self.share_quizzed().is_none_or(|(at, of)| at + 1 >= of);
        last && self
            .quiz
            .as_ref()
            .is_some_and(|q| q.state() == QuizState::Passed)
    }

    /// A share's quiz is passed and the next one's has not begun: its order's bytes are awaited,
    /// or are to be asked for again where the last ask gave none.
    pub fn next_share_waits(&self) -> bool {
        self.sharing.as_ref().is_some_and(|s| s.next_waits)
    }

    /// The bytes of a quiz's order are asked for and not in.
    pub fn order_asked(&self) -> bool {
        self.order_asked
    }

    /// Marks the order's bytes asked for: false where an ask is open already.
    pub(crate) fn asks_order(&mut self) -> bool {
        !core::mem::replace(&mut self.order_asked, true)
    }

    /// The order's answer is in: false where none was asked for, and it is not taken.
    pub(crate) fn order_answered(&mut self) -> bool {
        core::mem::replace(&mut self.order_asked, false)
    }

    /// This device's generator was asked for bytes and has not answered.
    pub fn device_asked(&self) -> bool {
        self.device_asked
    }

    /// The word the words made name at `place`, for the Words card and the quiz.
    /// For a key made as shares, the word of the share on screen.
    pub fn word(&self, place: usize, _: faraday_kernel::NoStick<'_>) -> Option<&'static str> {
        if let Some(s) = self.sharing.as_ref() {
            let i = s.dealt().get(s.at())?.indices().get(place)?;
            return Some(faraday_bip::slip39::word(*i));
        }
        let m = self.mnemonic.as_ref()?;
        m.indices().get(place).map(|&i| m.language().word(i))
    }

    /// The words made, as indices; the owner draws them and never copies them.
    pub fn indices(&self) -> Option<&[u16]> {
        self.mnemonic.as_ref().map(Mnemonic::indices)
    }

    /// The words made, space-separated, in a wiping text, for the session to load: this part's
    /// own, never lent to a screen.
    pub(crate) fn phrase(&self) -> Option<SecretText> {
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

    /// The words the entries name so far, in place: one for each whole 11 flips (the first flip
    /// the highest bit) or each whole group of rolls under direct selection, never the last, which
    /// is the checksum word: it is only ever read from the words made, behind their own Show. Only
    /// where the person can work each out by hand as it comes in (Coins, Dice read as flips, Dice
    /// that name words); a hashed source names none.
    pub fn words_so_far(&self) -> Vec<&'static str> {
        if self.shares() {
            return Vec::new();
        }
        let flips = matches!(self.way, Way::Coins | Way::DiceFlips);
        if !flips && self.way != Way::DiceWords {
            return Vec::new();
        }
        let most = self.words.saturating_sub(1);
        let mut out: Vec<u16> = Vec::new();
        if flips {
            let (mut index, mut n) = (0u16, 0);
            for heads in self.coins.flips() {
                if out.len() >= most {
                    break;
                }
                index = index << 1 | u16::from(heads);
                n += 1;
                if n == 11 {
                    out.push(index);
                    index = 0;
                    n = 0;
                }
            }
            faraday_crypto::Zeroize::zeroize(&mut index);
        } else {
            out.extend(self.dice.word_indices().take(most));
        }
        let words = out.iter().map(|&i| Language::English.word(i)).collect();
        faraday_crypto::Zeroize::zeroize(&mut out);
        words
    }

    /// Whether anything of the key is entered, which a Cancel would discard: entries, the words
    /// made or a passphrase.
    pub fn entered_any(&self) -> bool {
        !self.dice.is_empty()
            || !self.coins.is_empty()
            || !self.cards.is_empty()
            || !self.hex.is_empty()
            || !self.mixed.is_empty()
            || self.device.is_enough(self.strength())
            || self.entries_taken()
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
        let enough = match self.source() {
            Source::Hex => have == need,
            _ => have >= need,
        };
        enough && self.mix_refusal().is_none()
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
        if !way.offered(self.shares()) {
            return;
        }
        self.way = way;
        self.clear_entries();
    }

    /// Chooses the word count, forgetting what was entered. A count not on offer is left out.
    pub fn set_words(&mut self, words: usize) {
        if !self.counts().iter().any(|&c| usize::from(c) == words) || words == self.words {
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
        self.mixed.clear();
        self.mix_at = 0;
        self.rank = None;
        self.forget_made();
        self.note = None;
        self.entered.clear();
        self.rerolled = None;
        self.listed = None;
        self.words_page = false;
    }

    /// The key is added and its backup read back or skipped: the entries, the words, the master
    /// secret, the shares and the quiz go, and the length, the split and the option stay.
    pub fn finish(&mut self) {
        self.clear_entries();
    }

    /// Drops the words made and what stands on them: the entries they came from changed.
    fn forget_made(&mut self) {
        self.mnemonic = None;
        if let Some(s) = self.sharing.as_mut() {
            s.forget();
        }
        self.shown = false;
        self.quiz = None;
        self.order_asked = false;
        self.skip_ask = false;
        self.skipped = false;
    }

    /// A mix whose last source is taken (its words made, or about to be): the last commitment is
    /// dropped and that source is entered again, so Undo and Clear after the words leave a pad
    /// that can make them again, as they do outside a mix.
    fn reopen_last(&mut self) {
        if self.way == Way::Mix && self.mix_at > 0 && self.mix_at >= self.mix_list().len() {
            self.forget_made();
            self.mixed.pop();
            self.mix_at -= 1;
        }
    }

    /// Forgets the entries of the source being entered.
    pub fn clear_active(&mut self) {
        self.reopen_last();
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
        if matches!(self.source(), Source::Dice | Source::Coins) {
            self.entered.clear();
        }
        self.rerolled = None;
        self.listed = None;
        self.rank = None;
        self.note = None;
    }

    /// Takes back the last entry.
    pub fn undo(&mut self) {
        if self.rank.take().is_some() {
            return;
        }
        self.reopen_last();
        self.forget_made();
        self.rerolled = None;
        self.listed = None;
        let took = match self.source() {
            Source::Dice if self.by_die() => self.coins.pop().is_some(),
            Source::Dice => self.dice.pop().is_some(),
            Source::Coins => self.coins.pop().is_some(),
            _ => false,
        };
        if took {
            self.entered.pop();
        }
        match self.source() {
            Source::Dice | Source::Coins => {}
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
        if self.source() != Source::Dice || self.entries_taken() {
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
        if taken {
            self.entered.push(char::from(b'0' + face));
        }
        // Direct selection's 5 or 6 in a word's first five rolls is rolled again, and shown
        // struck until the next roll; under the other procedures a 6 is a face of the die.
        let direct = self.procedure().direct();
        self.rerolled = (!taken && direct && (5..=6).contains(&face)).then_some(face);
        self.note = (!taken && !direct).then_some(Note::DieHasSix);
    }

    /// A flip: heads or tails.
    pub fn flip(&mut self, heads: bool) {
        if !self.flip_active() || self.entries_taken() {
            return;
        }
        self.note = None;
        let (have, need) = self.progress();
        if have < need && self.coins.push(heads) {
            self.entered.push(if heads { 'H' } else { 'T' });
        }
    }

    /// A die's face read as a flip: 1, 2 or 3 is tails (0), 4, 5 or 6 heads (1).
    pub fn die_flip(&mut self, face: u8) {
        if !self.flip_active() || self.entries_taken() {
            return;
        }
        if !(1..=6).contains(&face) {
            self.note = Some(Note::DieHasSix);
            return;
        }
        self.note = None;
        let (have, need) = self.progress();
        if have < need && self.coins.push(face >= 4) {
            self.entered.push(char::from(b'0' + face));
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
        if self.source() != Source::Cards || self.entries_taken() {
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
        if self.source() == Source::Hex && have < need && !self.entries_taken() {
            self.hex.push(c.to_ascii_lowercase());
        }
    }

    /// A press asks the generator for its bytes: true when the ask is to be made (the source is
    /// the generator, the words are not made and no ask is open). The answer is awaited.
    pub(crate) fn asks_device(&mut self) -> bool {
        if self.source() != Source::Device || self.entries_taken() || self.device_asked {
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

    /// The generator's answer came with a stick in: it is not taken, and the ask is over.
    pub(crate) fn device_dropped(&mut self) {
        self.device_asked = false;
    }

    /// The generator had nothing to give.
    pub(crate) fn device_refused(&mut self) {
        self.device_asked = false;
        self.note = Some(Note::NoRandomness);
    }

    /// Done with the source entered, as its owner's onward press asks: nothing is made while a
    /// stick is in (`Facts::stick_in`), and the owner stays where it is.
    pub fn finish_entry(&mut self, view: &faraday_kernel::View<'_>) -> Finished {
        if view.facts.stick_in() {
            return Finished::Stick;
        }
        self.finish_now()
    }

    /// Done with the source entered: the words, or for a mix its commitment is taken and the next
    /// source is entered. Entries still to come make nothing and say how many are in.
    pub(crate) fn finish_now(&mut self) -> Finished {
        if self.made() {
            return Finished::Made;
        }
        // The secret is in and its shares are not: the split's bytes are asked for again.
        if self.secret().is_some() {
            return Finished::Deal;
        }
        if !self.ready() {
            let (have, need) = self.progress();
            self.note = Some(Note::EntryCount { have, need });
            return Finished::Short;
        }
        self.note = None;
        let strength = self.strength();
        if self.way == Way::Mix {
            let mut commitment = self.commitment();
            let taken = self.mixed.push(commitment);
            faraday_crypto::Zeroize::zeroize(&mut commitment);
            if !taken {
                return Finished::Short;
            }
            self.clear_active();
            self.mix_at += 1;
            if self.mix_at < self.mix_list().len() {
                return Finished::Next;
            }
            return match self.mixed.entropy(strength) {
                Ok(e) => self.words_from(e.as_bytes()),
                Err(_) => Finished::Short,
            };
        }
        let entropy = match self.source() {
            Source::Dice if self.by_die() => self.coins.entropy(strength),
            Source::Dice => self.dice_entropy(strength),
            Source::Coins => self.coins.entropy(strength),
            Source::Cards => self.cards.entropy(strength),
            Source::Hex => self.hex.entropy(),
            Source::Device => self.device.entropy(strength),
            // A mix is made above; the camera is open work; Seed XOR loads a key that already existed.
            Source::SeedXor | Source::Camera | Source::Mix => return Finished::Short,
        };
        match entropy {
            Ok(e) => self.words_from(e.as_bytes()),
            Err(_) => Finished::Short,
        }
    }

    /// The words the entropy names.
    fn words_from(&mut self, entropy: &[u8]) -> Finished {
        // The entropy of a key made as shares is its master secret.
        if let Some(s) = self.sharing.as_mut() {
            s.set_secret(entropy);
            return Finished::Deal;
        }
        match faraday_keys::words::from_entropy(Language::English, entropy) {
            Ok(m) => {
                self.mnemonic = Some(m);
                Finished::Made
            }
            Err(_) => Finished::Short,
        }
    }

    /// SHA-256 of the source entered, which a mix combines.
    fn commitment(&self) -> [u8; 32] {
        match self.source() {
            Source::Coins => self.coins.commitment(),
            Source::Cards => self.cards.commitment(),
            Source::Device => self.device.commitment(),
            Source::Hex => self.hex.commitment(),
            _ => self.dice.commitment(),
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
        self.shown = on && self.made();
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
    /// For a key made as shares, over the first share, or over the next one when the one before it
    /// is passed.
    pub fn begin_quiz(&mut self, fresh: &[u8]) {
        let seed = Quiz::seed(fresh);
        let quiz = if let Some(s) = self.sharing.as_mut() {
            let at = if s.next_waits { s.quizzed + 1 } else { 0 };
            let Some(share) = s.dealt().get(at) else {
                return;
            };
            let quiz = Quiz::new(share.indices(), WordList::Slip39, seed);
            s.quizzed = at;
            s.next_waits = false;
            quiz
        } else if let Some(m) = self.mnemonic.as_ref() {
            Quiz::new(m.indices(), WordList::Bip39(m.language()), seed)
        } else {
            return;
        };
        self.quiz = Some(quiz);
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
        let Some(asked) = quizzed(self.sharing.as_ref(), self.mnemonic.as_ref()) else {
            return false;
        };
        let Some(q) = self.quiz.as_mut() else {
            return false;
        };
        let right = q.confirm(asked);
        // A share's quiz passed: the next share's begins once its bytes are in.
        if right
            && q.state() == QuizState::Passed
            && let Some(s) = self.sharing.as_mut()
            && s.quizzed + 1 < s.dealt().len()
        {
            s.next_waits = true;
        }
        right
    }

    /// Asks the word again after a wrong answer.
    pub fn quiz_retry(&mut self) {
        if let Some(asked) = quizzed(self.sharing.as_ref(), self.mnemonic.as_ref())
            && let Some(q) = self.quiz.as_mut()
        {
            q.retry(asked);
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

    /// Turns the share on screen to the one the quiz asks, hidden until shown.
    pub fn turn_to_quizzed(&mut self) {
        if let Some(s) = self.sharing.as_mut() {
            s.turn_to_quizzed();
        }
        self.shown = false;
    }

    /// Takes back a Skip asked.
    pub fn skip_not(&mut self) {
        self.skip_ask = false;
    }
}

/// The words the quiz asks: the share's it is on, or the key's.
fn quizzed<'a>(sharing: Option<&'a Sharing>, words: Option<&'a Mnemonic>) -> Option<&'a [u16]> {
    match sharing {
        Some(s) => s.dealt().get(s.quizzed).map(|share| share.indices()),
        None => words.map(Mnemonic::indices),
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
        self.listed = None;
        AtLock::hide(&mut self.pass);
    }

    /// Nothing secret stands with a stick in: the words, the list and Words so far's page close
    /// (the runtime hides the rest), and the passphrase field empties.
    fn stick_arrived(&mut self) {
        self.shown = false;
        self.set_words_page(false);
        AtLock::stick_arrived(&mut self.pass);
    }

    /// Every entry, the words, the quiz and the passphrase are wiped.
    fn at_lock(&mut self) {
        self.clear_entries();
        self.mix = [false; MEMBERS.len()];
        self.locked = false;
        self.typing = None;
        AtLock::at_lock(&mut self.pass);
    }
}
