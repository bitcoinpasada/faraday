//! The backup quiz over the words made: each word asked once, in an order the session's
//! randomness shuffled, four choices a word (`main`'s `quiz.rs`). A SLIP-39 key has one quiz a
//! share, one after the other.

use faraday_bip::bip39::Language;
use faraday_bip::slip39::{self, MAX_WORDS};
use faraday_crypto::{Zeroize, ZeroizeOnDrop};

/// The list a quiz's words are of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WordList {
    /// A BIP-39 list.
    Bip39(Language),
    /// SLIP-39's list, of a share's words.
    Slip39,
}

impl WordList {
    /// The word at `index`.
    #[must_use]
    pub fn word(self, index: u16) -> &'static str {
        match self {
            WordList::Bip39(lang) => lang.word(index),
            WordList::Slip39 => slip39::word(index),
        }
    }

    fn len(self) -> usize {
        match self {
            WordList::Bip39(lang) => lang.words().len(),
            WordList::Slip39 => slip39::WORDLIST_LEN,
        }
    }

    /// How many words but `right` start with `prefix`, and the one at place `k` of them.
    fn similar(self, prefix: &str, right: u16, k: usize) -> (usize, Option<u16>) {
        let pick = |of: &mut dyn Iterator<Item = u16>| {
            let mut n = 0;
            let mut found = None;
            for i in of.filter(|&i| i != right) {
                if n == k {
                    found = Some(i);
                }
                n += 1;
            }
            (n, found)
        };
        match self {
            WordList::Bip39(lang) => pick(&mut lang.candidates(prefix)),
            WordList::Slip39 => pick(&mut slip39::candidates(prefix)),
        }
    }
}

/// How many choices a word is asked with.
pub const CHOICES: usize = 4;

/// Where the quiz stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QuizState {
    /// A word is asked.
    Asking,
    /// The last answer was wrong; it waits for Ask again.
    Wrong,
    /// Every word was answered.
    Passed,
}

/// A quiz over one set of words. It holds the order the words are asked in and the choices of the
/// word asked, which name the words: wiped when it is dropped.
pub struct Quiz {
    order: [u8; MAX_WORDS],
    len: u8,
    done: u8,
    choices: [u16; CHOICES],
    correct: u8,
    wrong: u8,
    picked: Option<u8>,
    state: QuizState,
    rng: u64,
    list: WordList,
}

impl Zeroize for Quiz {
    fn zeroize(&mut self) {
        self.order.zeroize();
        self.choices.zeroize();
        self.len = 0;
        self.done = 0;
        self.correct = 0;
        self.wrong = 0;
        self.picked = None;
        self.rng = 0;
    }
}

impl Drop for Quiz {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl ZeroizeOnDrop for Quiz {}

impl Quiz {
    /// The seed the order and the choices come from: the first eight bytes of fresh randomness.
    pub fn seed(fresh: &[u8]) -> u64 {
        let mut seed = [0u8; 8];
        for (to, from) in seed.iter_mut().zip(fresh) {
            *to = *from;
        }
        let out = u64::from_le_bytes(seed);
        seed.zeroize();
        out
    }

    /// A quiz over `indices`, asked in an order `seed` shuffles.
    pub fn new(indices: &[u16], list: WordList, seed: u64) -> Self {
        let len = indices.len().min(MAX_WORDS);
        let mut q = Quiz {
            order: [0; MAX_WORDS],
            len: len as u8,
            done: 0,
            choices: [0; CHOICES],
            correct: 0,
            wrong: 0,
            picked: None,
            state: QuizState::Asking,
            // xorshift has no zero state.
            rng: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
            list,
        };
        for (i, p) in q.order.iter_mut().enumerate().take(len) {
            *p = i as u8;
        }
        for i in (1..len).rev() {
            let j = q.next_below(i as u32 + 1) as usize;
            q.order.swap(i, j);
        }
        q.pose(indices);
        q
    }

    fn next_below(&mut self, n: u32) -> u32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) % u64::from(n.max(1))) as u32
    }

    /// Where the quiz stands.
    pub fn state(&self) -> QuizState {
        self.state
    }

    /// The place, in the words, of the one asked.
    pub fn position(&self) -> usize {
        usize::from(self.order[usize::from(self.done.min(self.len.saturating_sub(1)))])
    }

    /// The four words offered, as indices into the list.
    pub fn choices(&self) -> &[u16] {
        &self.choices
    }

    /// The word a choice names.
    pub fn choice(&self, slot: usize) -> &'static str {
        self.choices.get(slot).map_or("", |&i| self.list.word(i))
    }

    /// Which choice is the right one.
    pub fn correct_slot(&self) -> usize {
        usize::from(self.correct)
    }

    /// Which choice was answered wrongly, while the quiz waits for Ask again.
    pub fn wrong_slot(&self) -> Option<usize> {
        (self.state == QuizState::Wrong).then_some(usize::from(self.wrong))
    }

    /// The choice checked and not yet confirmed.
    pub fn picked(&self) -> Option<usize> {
        self.picked.map(usize::from)
    }

    /// Words answered, words in all.
    pub fn progress(&self) -> (usize, usize) {
        (usize::from(self.done), usize::from(self.len))
    }

    /// Checks one choice; Continue answers with it.
    pub fn pick(&mut self, slot: usize) {
        if self.state == QuizState::Asking && slot < CHOICES {
            self.picked = Some(slot as u8);
        }
    }

    /// Answers with the choice checked: true when it was right. Nothing checked answers nothing.
    pub fn confirm(&mut self, indices: &[u16]) -> bool {
        let Some(slot) = self.picked.map(usize::from) else {
            return false;
        };
        self.answer(slot, indices)
    }

    fn answer(&mut self, slot: usize, indices: &[u16]) -> bool {
        if self.state != QuizState::Asking || slot >= CHOICES {
            return false;
        }
        self.picked = None;
        if slot == self.correct_slot() {
            self.done += 1;
            if self.done >= self.len {
                self.state = QuizState::Passed;
                self.choices.zeroize();
            } else {
                self.pose(indices);
            }
            true
        } else {
            self.wrong = slot as u8;
            self.state = QuizState::Wrong;
            false
        }
    }

    /// Asks the same word again after a wrong answer.
    pub fn retry(&mut self, indices: &[u16]) {
        if self.state == QuizState::Wrong {
            self.state = QuizState::Asking;
            self.picked = None;
            self.pose(indices);
        }
    }

    /// Poses the next word: the right one, a decoy that starts with the same letter where the
    /// list has one, and two others, in a random order.
    fn pose(&mut self, indices: &[u16]) {
        let Some(&right) = indices.get(self.position()) else {
            return;
        };
        let mut picks = [right; CHOICES];
        let mut prefix = [0u8; 4];
        let list = self.list;
        let first = list.word(right).chars().next().unwrap_or('a');
        let prefix = first.encode_utf8(&mut prefix);
        let (similar, _) = list.similar(prefix, right, 0);
        picks[1] = if similar > 0 {
            let k = self.next_below(similar as u32) as usize;
            list.similar(prefix, right, k).1.unwrap_or(right)
        } else {
            self.random_word_except(&picks[..1])
        };
        picks[2] = self.random_word_except(&picks[..2]);
        picks[3] = self.random_word_except(&picks[..3]);
        let slot = self.next_below(CHOICES as u32) as usize;
        let mut next = 1;
        for (s, c) in self.choices.iter_mut().enumerate() {
            if s == slot {
                *c = picks[0];
            } else {
                *c = picks[next];
                next += 1;
            }
        }
        self.correct = slot as u8;
        picks.zeroize();
    }

    fn random_word_except(&mut self, taken: &[u16]) -> u16 {
        loop {
            let w = self.next_below(self.list.len() as u32) as u16;
            if !taken.contains(&w) {
                return w;
            }
        }
    }
}
