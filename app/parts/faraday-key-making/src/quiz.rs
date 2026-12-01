//! The backup quiz over the words made: each word asked once, in an order the session's
//! randomness shuffled, four choices a word (`main`'s `quiz.rs`).

use faraday_bip::bip39::Language;
use faraday_bip::slip39::MAX_WORDS;
use faraday_crypto::{Zeroize, ZeroizeOnDrop};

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
    pub fn new(indices: &[u16], lang: Language, seed: u64) -> Self {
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
        };
        for (i, p) in q.order.iter_mut().enumerate().take(len) {
            *p = i as u8;
        }
        for i in (1..len).rev() {
            let j = q.next_below(i as u32 + 1) as usize;
            q.order.swap(i, j);
        }
        q.pose(indices, lang);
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
    pub fn confirm(&mut self, indices: &[u16], lang: Language) -> bool {
        let Some(slot) = self.picked.map(usize::from) else {
            return false;
        };
        self.answer(slot, indices, lang)
    }

    fn answer(&mut self, slot: usize, indices: &[u16], lang: Language) -> bool {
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
                self.pose(indices, lang);
            }
            true
        } else {
            self.wrong = slot as u8;
            self.state = QuizState::Wrong;
            false
        }
    }

    /// Asks the same word again after a wrong answer.
    pub fn retry(&mut self, indices: &[u16], lang: Language) {
        if self.state == QuizState::Wrong {
            self.state = QuizState::Asking;
            self.picked = None;
            self.pose(indices, lang);
        }
    }

    /// Poses the next word: the right one, a decoy that starts with the same letter where the
    /// list has one, and two others, in a random order.
    fn pose(&mut self, indices: &[u16], lang: Language) {
        let Some(&right) = indices.get(self.position()) else {
            return;
        };
        let mut picks = [right; CHOICES];
        let mut prefix = [0u8; 4];
        let first = lang.word(right).chars().next().unwrap_or('a');
        let prefix = first.encode_utf8(&mut prefix);
        let similar = lang.candidates(prefix).filter(|&i| i != right).count();
        picks[1] = if similar > 0 {
            let k = self.next_below(similar as u32) as usize;
            lang.candidates(prefix)
                .filter(|&i| i != right)
                .nth(k)
                .unwrap_or(right)
        } else {
            self.random_word_except(&picks[..1], lang)
        };
        picks[2] = self.random_word_except(&picks[..2], lang);
        picks[3] = self.random_word_except(&picks[..3], lang);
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

    fn random_word_except(&mut self, taken: &[u16], lang: Language) -> u16 {
        loop {
            let w = self.next_below(lang.words().len() as u32) as u16;
            if !taken.contains(&w) {
                return w;
            }
        }
    }
}
