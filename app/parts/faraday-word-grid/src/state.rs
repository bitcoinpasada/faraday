//! The part's state: the words typed on a list, on the computer's keyboard into text or on the
//! list's own keyboard (`main`'s `EntryState::{typed, keys, language_at, word_count}`).

use core::fmt;

use faraday_bip::bip39::Language;
use faraday_kernel::{AtLock, Holds, Public};
use faraday_text::secret::SecretText;
use zeroize::Zeroize;

use crate::entry::{ENTRY_WORDS, MAX_CANDIDATES, WordEntry};
use crate::words::{self, WordKey};
use crate::{COUNTS, LANGUAGES, on_screen};

/// Why the words typed are not a list of words of the list.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The word in this place (counted from 1) is on no word of the list at this place of
    /// [`LANGUAGES`].
    NotInList {
        /// The word's place, counted from 1.
        at: u16,
        /// The place of the language in the list.
        language: u8,
    },
    /// The box in this place (counted from 1) is empty, with a word after it.
    Empty {
        /// The box's place, counted from 1.
        at: u16,
    },
}

/// The words' indices on the list: inline, wiped on drop, never copied and printed by count only.
pub struct Indices {
    words: [u16; ENTRY_WORDS],
    n: usize,
}

impl Indices {
    fn new() -> Indices {
        Indices {
            words: [0; ENTRY_WORDS],
            n: 0,
        }
    }

    fn push(&mut self, i: u16) -> bool {
        if self.n == ENTRY_WORDS {
            return false;
        }
        self.words[self.n] = i;
        self.n += 1;
        true
    }

    /// The indices, in order.
    pub fn as_slice(&self) -> &[u16] {
        &self.words[..self.n]
    }
}

impl Drop for Indices {
    fn drop(&mut self) {
        self.words.zeroize();
        self.n = 0;
    }
}

impl fmt::Debug for Indices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Indices({} words)", self.n)
    }
}

/// The words typed: the text of a Latin list, or the entry of a list with a keyboard of its own.
/// It holds no plain text outside `SecretText` and the entry's inline keys, has no `Clone`, and
/// its `Debug` names a count only.
pub struct State {
    /// The BIP-39 list the words are typed from, by its place in [`LANGUAGES`].
    pub(crate) language_at: u8,
    /// How many words were chosen, 0 until one is: 12 boxes.
    pub(crate) count: u8,
    /// The words as typed, for a list typed on the computer's keyboard.
    pub(crate) typed: SecretText,
    /// The word entry, for a list typed on an on-screen keyboard; `None` for a Latin list, whose
    /// words are typed into `typed`.
    pub(crate) keys: Option<Box<WordEntry>>,
    /// What the last key did, for the owner.
    pub(crate) last: Option<WordKey>,
    /// The caret of a Latin list, in characters of `typed`; `None` at the end.
    pub(crate) at: Option<usize>,
    /// The caret in the keys of the word open on a list's own keyboard; `None` at their end.
    pub(crate) keyed_at: Option<usize>,
    /// The word counts offered: BIP-39's ([`COUNTS`]) unless the owner offers others.
    pub(crate) counts: &'static [u8],
    /// Whether a list other than English may be chosen.
    pub(crate) other_lists: bool,
    /// A word once taken is drawn as bullets, and the caret of one opened again stays at its end.
    pub(crate) masked: bool,
}

impl Default for State {
    fn default() -> State {
        State::new()
    }
}

/// The entry a list is typed on: up to 24 words, as many as are taken when the key is added.
fn typer(lang: Language) -> Box<WordEntry> {
    Box::new(WordEntry::new(lang, 24))
}

impl State {
    /// An empty entry on English.
    #[must_use]
    pub fn new() -> State {
        State {
            language_at: 0,
            count: 0,
            typed: SecretText::new(),
            keys: None,
            last: None,
            at: None,
            keyed_at: None,
            counts: &COUNTS,
            other_lists: true,
            masked: false,
        }
    }

    /// The BIP-39 list the words are typed from.
    #[must_use]
    pub fn language(&self) -> Language {
        LANGUAGES[usize::from(self.language_at) % LANGUAGES.len()]
    }

    /// Its place in [`LANGUAGES`].
    #[must_use]
    pub fn language_at(&self) -> u8 {
        self.language_at
    }

    /// An empty entry on English that offers only `counts` and no other list: a form whose words
    /// are English's at lengths of its own (Electrum's 12 or 13, `docs/KEY-FORMS.md` §8.1).
    #[must_use]
    pub fn english_only(counts: &'static [u8]) -> State {
        let mut state = State::new();
        state.counts = counts;
        state.other_lists = false;
        state
    }

    /// This entry with a word drawn as bullets once it is taken: words typed back against a copy
    /// (`main`'s `Cells::masked`).
    #[must_use]
    pub fn hidden_once_taken(mut self) -> State {
        self.masked = true;
        self
    }

    /// The word counts the grid offers, each a chip.
    #[must_use]
    pub fn counts(&self) -> &'static [u8] {
        self.counts
    }

    /// How many word boxes the choice asks for: 12 until another count is chosen.
    #[must_use]
    pub fn chosen(&self) -> usize {
        if self.counts.contains(&self.count) {
            usize::from(self.count)
        } else {
            12
        }
    }

    /// How many word boxes to show with `filled` words in: the count chosen, or all 24 once the
    /// words run past it.
    #[must_use]
    pub fn boxes(&self, filled: usize) -> usize {
        let chosen = self.chosen();
        if filled > chosen { 24 } else { chosen }
    }

    /// How many words are in: taken, on a list's own keyboard; typed whole, on a Latin one.
    #[must_use]
    pub fn filled(&self) -> usize {
        match self.keys.as_ref() {
            Some(w) => w.committed(),
            None => self.typed.split_whitespace().count(),
        }
    }

    /// How many words are taken: all in but the one being typed, at the end or, with the caret
    /// past its first letter, in its box.
    #[must_use]
    pub fn taken(&self) -> usize {
        if let Some(w) = self.keys.as_ref() {
            return w.committed();
        }
        let (first, word) = self.typing();
        let begun = !self.typed.is_empty() && !self.typed.ends_with(' ');
        let at_end = first + word.chars().count() == self.typed.chars().count();
        let inside = !word.is_empty() && self.at.is_some_and(|at| at > first);
        let typing = usize::from(begun) + usize::from(inside && !(begun && at_end));
        self.filled().saturating_sub(typing)
    }

    /// How many places before the last hold no word on a Latin list: words emptied, whose boxes
    /// wait for another.
    #[must_use]
    pub(crate) fn emptied(&self) -> usize {
        let places = self.typed.split(' ').count().saturating_sub(1);
        let before = self.typed.split(' ').take(places);
        before.filter(|w| w.is_empty()).count()
    }

    /// Whether any word or key is held: a typed secret.
    #[must_use]
    pub fn holds_any(&self) -> bool {
        !self.typed.is_empty() || self.keys.as_ref().is_some_and(|w| w.holds_any())
    }

    /// Nothing is typed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.holds_any()
    }

    /// What the last key did.
    #[must_use]
    pub fn last(&self) -> Option<WordKey> {
        self.last
    }

    /// The entry of a list with a keyboard of its own.
    #[must_use]
    pub fn keys(&self) -> Option<&WordEntry> {
        self.keys.as_deref()
    }

    /// The caret of a Latin list in characters of its text; `None` at the end.
    #[must_use]
    pub fn at(&self) -> Option<usize> {
        self.at
    }

    /// The words typed as text, for a Latin list: a secret, read only to be drawn masked.
    #[must_use]
    pub fn typed(&self) -> &str {
        self.typed.as_str()
    }

    /// A press that put the caret at `to`: in a Latin list's text, at that character; on a list's
    /// own keyboard, on the word of that cell, opened again where it was taken.
    pub(crate) fn place(&mut self, to: usize) {
        self.last = None;
        if let Some(w) = self.keys.as_mut() {
            self.keyed_at = w.press_cell(to / crate::STRIDE, to % crate::STRIDE, self.masked);
        } else {
            let n = self.typed.chars().count();
            self.at = (to < n).then_some(to);
        }
    }

    /// The word of a Latin list's text the caret is in, or the one at its end: the characters of
    /// the text before it, and the word, empty where none is begun.
    pub(crate) fn typing(&self) -> (usize, &str) {
        let mut first = 0;
        let mut word = "";
        for (n, w) in self.typed.split(' ').enumerate() {
            if n > 0 {
                first += word.chars().count() + 1;
            }
            word = w;
            if self.at.is_some_and(|at| at <= first + w.chars().count()) {
                break;
            }
        }
        (first, word)
    }

    /// The words the one being typed can become, in the order they are offered: what is drawn and
    /// what [`crate::Msg::Pick`] takes, by place. None where no letter is typed, and none for a word
    /// taken in an entry that hides those: it would be read off the candidates.
    #[must_use]
    pub fn candidates(&self) -> Vec<u16> {
        if let Some(w) = self.keys.as_ref() {
            return w.candidates().collect();
        }
        let (first, word) = self.typing();
        let len = word.chars().count();
        let taken = first + len < self.typed.chars().count();
        if word.is_empty() || (self.masked && taken) {
            return Vec::new();
        }
        let mut found = words::typed_candidates(self.language(), word);
        found.truncate(MAX_CANDIDATES);
        found
    }

    /// Takes candidate `n` in place of the word being typed, as a Space after it does; the caret
    /// goes to the end, where the next word is typed.
    pub(crate) fn pick(&mut self, n: usize) {
        self.last = None;
        self.keyed_at = None;
        if let Some(w) = self.keys.as_mut() {
            w.commit_candidate(n);
            return;
        }
        let Some(taken) = self
            .candidates()
            .get(n)
            .and_then(|&i| self.language().typed(i))
        else {
            return;
        };
        let (first, word) = self.typing();
        let from = words::byte_of(&self.typed, first);
        let tail = SecretText::of(&self.typed[from + word.len()..]);
        self.typed.truncate(from);
        for c in taken.as_chars() {
            self.typed.push(*c);
        }
        if tail.is_empty() {
            self.typed.push(' ');
        }
        self.typed.push_str(&tail);
        self.at = None;
    }

    /// Starts the on-screen keyboard's words over on the list chosen.
    pub(crate) fn restart_keys(&mut self) {
        let lang = self.language();
        self.keys = on_screen(lang).then(|| typer(lang));
    }

    /// Clears the words: the words, the count and the refusal's source.
    pub(crate) fn clear_words(&mut self) {
        self.count = 0;
        self.typed.clear();
        self.last = None;
        self.at = None;
        self.keyed_at = None;
        if self.keys.is_some() {
            self.restart_keys();
        }
    }

    /// Chooses the list `at`: a list with a keyboard of its own starts its words over; one typed in
    /// Latin letters keeps them.
    pub(crate) fn choose_language(&mut self, at: u8, lang: Language) {
        self.language_at = at;
        self.last = None;
        self.at = None;
        self.keyed_at = None;
        self.keys = on_screen(lang).then(|| typer(lang));
    }

    /// Puts the words `idx` of `lang`, at its place `at` in [`LANGUAGES`], in as typed, with the
    /// count set to theirs: pasted words, each already on the list.
    pub(crate) fn put_words(&mut self, at: u8, idx: &[u16]) {
        self.language_at = at;
        let lang = self.language();
        if on_screen(lang) {
            let mut w = typer(lang);
            for &i in idx {
                w.put(i);
            }
            self.keys = Some(w);
            self.typed.clear();
        } else {
            self.typed.clear();
            for &i in idx {
                if let Some(t) = lang.typed(i) {
                    for c in t.as_chars() {
                        self.typed.push(*c);
                    }
                }
                self.typed.push(' ');
            }
            self.keys = None;
        }
        self.count = u8::try_from(idx.len()).unwrap_or(0);
        self.last = None;
        self.at = None;
        self.keyed_at = None;
    }

    /// Puts words typed as text in, a sample's or words read from a file: on the keyboard's words
    /// where it has them.
    pub(crate) fn fill(&mut self, text: &str) {
        let lang = self.language();
        if self.keys.is_some() {
            let mut w = typer(lang);
            // Each word is taken only as it is written: where one is on no list, none goes in,
            // never another its letters lead to.
            let all = text
                .split_whitespace()
                .all(|word| word.chars().all(|c| w.type_char(c)) && w.take_whole());
            self.keys = Some(if all { w } else { typer(lang) });
        } else {
            self.typed.clear();
            for word in text.split_whitespace() {
                self.typed.push_str(word);
                self.typed.push(' ');
            }
        }
        self.last = None;
        self.at = None;
        self.keyed_at = None;
    }

    /// Takes the word being typed on the entry, then gives the indices of the words typed, or
    /// the first that is on no list.
    pub fn take_indices(&mut self) -> Result<Indices, Fault> {
        let language = self.language_at;
        let lang = self.language();
        let mut out = Indices::new();
        if let Some(w) = self.keys.as_mut() {
            // A word opened again and left as it was is taken again as it was; one changed, only
            // as a word typed is.
            let opened = w.is_open();
            w.close_word();
            w.take_typed();
            if opened && !w.is_open() {
                // The words held for it are back, and the letters typed after them, which are the
                // word being typed again, with the caret at their end.
                self.keyed_at = None;
                w.take_typed();
            }
            // A word begun and not taken, or one open for an edit with the words after it held
            // aside, is on show and is no word: the words before it alone are not the key.
            if w.unfinished() {
                let at = u16::try_from(w.committed() + 1).unwrap_or(u16::MAX);
                return Err(if w.prefix().is_empty() {
                    Fault::Empty { at }
                } else {
                    Fault::NotInList { at, language }
                });
            }
            for i in w.committed_indices() {
                out.push(i);
            }
            return Ok(out);
        }
        // What is drawn in a box is the word in its place, and what is taken is the boxes in their
        // order: an empty one with a word after it is none to pass over.
        let typed = self.typed.trim_end_matches(' ');
        if typed.is_empty() {
            return Ok(out);
        }
        for (k, word) in typed.split(' ').enumerate() {
            let at = u16::try_from(k + 1).unwrap_or(u16::MAX);
            if word.is_empty() {
                return Err(Fault::Empty { at });
            }
            let Some(i) = words::typed_index(lang, word) else {
                return Err(Fault::NotInList { at, language });
            };
            if !out.push(i) {
                break;
            }
        }
        Ok(out)
    }

    /// Wipes the words and the keys; the list and the count stay.
    pub(crate) fn wipe(&mut self) {
        self.typed.clear();
        if let Some(w) = self.keys.as_mut() {
            w.wipe();
        }
        self.last = None;
        self.at = None;
        self.keyed_at = None;
    }
}

/// Counts only, never a word.
impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            // not shown: a Debug impl, for developers
            "word_grid::State({} words, list {})",
            self.filled(),
            self.language_at
        )
    }
}

impl AtLock for State {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.holds_any(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// The words stay; nothing here is on show but what is typed, and masking is the feature's.
    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.wipe();
    }
}

#[cfg(test)]
mod leak {
    use super::Indices;
    use faraday_leak_scan::Leak;

    /// Invariant: an `Indices` wipes the words' list indices when it drops.
    /// Regression: `Indices`' `Drop` stopped clearing its words, so a seed's word indices stayed in their block after Convert.
    /// Owner: app
    #[test]
    fn dropped_indices_wipe_their_words() {
        let words: Vec<u16> = (0..12u16).map(|i| 1000 + i * 131).collect();
        let form: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert!(Leak::wiped(&form, || {
            let mut out = Indices::new();
            for w in &words {
                out.push(*w);
            }
            out
        }));
    }
}
