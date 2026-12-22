//! A copy of a seed by hand is checked by its form: the words are typed back, a SeedQR is
//! scanned. The typed check and the rules for the SeedQR the copy was drawn from
//! (`main`'s `copy_check.rs`). The words are typed through the word grid part, a passphrase
//! on paper through the passphrase field; each is held in a wiping type and gone when the check is
//! dropped or locked.
//! The presses that open, type into and compare the check are the wallet backup's. An application
//! part, so that the wallet backup and the seed checks hold one check (01 Rule A1); the copy grid,
//! its size and its mark are the feature's that draws it.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

use faraday_bip::bip39::Language;
use faraday_kernel::{AtLock, Ctx, Holds};
use faraday_keys::Keys;
use faraday_keys::words::from_compact_seedqr;
use faraday_pass_field as pass;
use faraday_port::event::Key;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_word_grid as grid;

/// What a key typed into the check asks of the backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typed {
    /// Nothing more.
    Nothing,
    /// The check closes.
    Close,
    /// The passphrase typed is compared.
    Compare,
    /// The words typed are compared once the last is taken.
    Words,
}

/// The scans without a match after which Keep the words only moves to the item's foot.
pub const MISSES: u8 = 3;

/// The words' BIP-39 numbers a drawn SeedQR holds, wiped when dropped, never copied or printed.
pub struct Numbers(zeroize::Zeroizing<Vec<u16>>);

impl Numbers {
    /// The numbers, in order.
    #[must_use]
    pub fn as_slice(&self) -> &[u16] {
        &self.0
    }
}

impl std::fmt::Debug for Numbers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Numbers({} words)", self.0.len())
    }
}

/// The words' numbers a drawn SeedQR holds: a Standard SeedQR's digits four to a word, or a
/// Compact SeedQR's 16 or 32 bytes. The digits are read without the checksum, so a copy with one
/// word wrong still reads and the word is named.
#[must_use]
pub fn copy_indices(bytes: &[u8]) -> Option<Numbers> {
    if !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit) {
        if !matches!(bytes.len(), 48 | 96) {
            return None;
        }
        let mut out = Numbers(zeroize::Zeroizing::new(Vec::with_capacity(bytes.len() / 4)));
        for chunk in bytes.chunks(4) {
            let v = chunk
                .iter()
                .fold(0u16, |v, &c| v * 10 + u16::from(c - b'0'));
            if v >= 2048 {
                return None;
            }
            out.0.push(v);
        }
        return Some(out);
    }
    let m = from_compact_seedqr(bytes, faraday_bip::bip39::Language::English).ok()?;
    Some(Numbers(zeroize::Zeroizing::new(m.indices().to_vec())))
}

/// Compares the words typed in `words` with key `i`'s Electrum words, by
/// `Keys::electrum_words_match` (which puts both through Electrum's normalisation, so capitals
/// match): they match, or the first word that differs, counting from one. `None` where key `i` is
/// not an Electrum key. Nothing typed, or a word not on the list, is a copy whose first word
/// differs.
#[must_use]
pub fn electrum_words_match(
    keys: &Keys,
    i: usize,
    words: &mut WordCheck,
) -> Option<faraday_keys::CopyCheck> {
    let typed = words
        .grid_mut()
        .and_then(|g| g.take_indices().ok())
        .map(|idx| {
            let mut typed = SecretText::new();
            for (k, w) in idx.as_slice().iter().enumerate() {
                if k > 0 {
                    typed.push(' ');
                }
                typed.push_str(Language::English.word(*w));
            }
            typed
        })
        .unwrap_or_default();
    keys.electrum_words_match(i, typed.as_str())
}

/// Whether the extension typed in `extension` is key `i`'s Electrum extension, by
/// `Keys::electrum_extension_matches` (Electrum's normalisation on both). `None` where key `i` is
/// not an Electrum key.
#[must_use]
pub fn electrum_extension_matches(keys: &Keys, i: usize, extension: &WordCheck) -> Option<bool> {
    keys.electrum_extension_matches(i, extension.whole().as_str())
}

/// What a check types into.
enum Into {
    /// The words, through the word grid.
    Words(grid::State),
    /// A passphrase on paper, typed back whole in the passphrase field.
    Passphrase(pass::State),
}

/// The typed check of a copy of the words or of a passphrase on paper, while it is
/// open: what is typed so far.
#[derive(AtLock)]
pub struct WordCheck {
    /// What is typed.
    #[lock(typed)]
    into: Into,
    /// What the last comparison found, until the next key.
    #[lock(public)]
    error: Option<Text>,
    /// The seed's word count.
    #[lock(public)]
    count: usize,
}

impl WordCheck {
    /// A check of the words with nothing typed, for a seed of `count` words; on an on-screen
    /// keyboard when `on_keys`.
    #[must_use]
    pub fn words(count: usize, on_keys: bool) -> WordCheck {
        WordCheck {
            into: Into::Words(grid::State::new(on_keys).hidden_once_taken()),
            error: None,
            count,
        }
    }

    /// A check of an Electrum key's `count` words, 12 or 13 of the English list, with nothing
    /// typed (`docs/KEY-FORMS.md` §8.4); on an on-screen keyboard when `on_keys`. The words are
    /// compared by [`electrum_words_match`].
    #[must_use]
    pub fn electrum_words(count: usize, on_keys: bool) -> WordCheck {
        WordCheck {
            into: Into::Words(
                grid::State::english_only(on_keys, &faraday_bip::electrum::WORD_COUNTS)
                    .hidden_once_taken(),
            ),
            error: None,
            count,
        }
    }

    /// A check of an Electrum key's extension on paper, typed back whole in the pass field's
    /// Electrum kind, with nothing typed. Offered only where the key has an extension.
    #[must_use]
    pub fn electrum_extension() -> WordCheck {
        WordCheck {
            into: Into::Passphrase(pass::State::new(
                pass::Kind::Electrum,
                pass::Where::CopyCheck,
            )),
            error: None,
            count: 0,
        }
    }

    /// A check of a passphrase on paper, typed back whole, with nothing typed.
    #[must_use]
    pub fn passphrase() -> WordCheck {
        WordCheck {
            into: Into::Passphrase(pass::State::new(pass::Kind::Bip39, pass::Where::CopyCheck)),
            error: None,
            count: 0,
        }
    }

    /// The seed's word count.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// What the last comparison found.
    #[must_use]
    pub fn error(&self) -> Option<&Text> {
        self.error.as_ref()
    }

    /// The word grid, for a check of the words.
    #[must_use]
    pub fn grid(&self) -> Option<&grid::State> {
        match &self.into {
            Into::Words(g) => Some(g),
            Into::Passphrase(_) => None,
        }
    }

    /// The word grid, to give it a press (a list or a candidate).
    pub fn grid_mut(&mut self) -> Option<&mut grid::State> {
        match &mut self.into {
            Into::Words(g) => Some(g),
            Into::Passphrase(_) => None,
        }
    }

    /// The passphrase field, for a check of a passphrase on paper: what its owner draws.
    #[must_use]
    pub fn pass(&self) -> Option<&pass::State> {
        match &self.into {
            Into::Passphrase(p) => Some(p),
            Into::Words(_) => None,
        }
    }

    /// A press on the passphrase field of a check of a passphrase on paper (its box, its eye, its
    /// caret); nothing on any other check.
    pub fn pass_press(&mut self, press: pass::Press, cx: &Ctx<'_>) {
        if let Into::Passphrase(p) = &mut self.into {
            let _ = pass::update(p, pass::Msg::Press(press), cx);
        }
    }

    /// The passphrase typed back whole; empty for the words.
    #[must_use]
    pub fn whole(&self) -> SecretText {
        match &self.into {
            Into::Passphrase(p) => p.job_copy(),
            Into::Words(_) => SecretText::new(),
        }
    }

    /// How many words are taken: all but the one being typed.
    #[must_use]
    pub fn taken(&self) -> usize {
        match &self.into {
            Into::Words(g) => {
                let t = g.typed();
                match g.keys() {
                    Some(w) => w.committed(),
                    None if t.ends_with(' ') => g.filled(),
                    None => g.filled().saturating_sub(1),
                }
            }
            Into::Passphrase(_) => 0,
        }
    }

    /// Whether anything is typed.
    #[must_use]
    pub fn holds_any(&self) -> bool {
        match &self.into {
            Into::Words(g) => g.holds_any(),
            Into::Passphrase(p) => p.holds_any(),
        }
    }

    /// One key typed into the check: the words go through the word grid, with a word's four-digit
    /// number accepted, a passphrase into its field.
    pub fn key(&mut self, key: Key, cx: &Ctx<'_>) -> Typed {
        match &mut self.into {
            Into::Words(g) => {
                let _ = grid::update(g, grid::Msg::Key(key, true), cx);
                match g.last() {
                    Some(grid::WordKey::Escape) => Typed::Close,
                    Some(grid::WordKey::Enter) => {
                        // The word as typed is taken, as a space takes it.
                        let _ = grid::update(g, grid::Msg::Key(Key::Char(' '), true), cx);
                        Typed::Words
                    }
                    _ => Typed::Words,
                }
            }
            Into::Passphrase(p) => {
                let key = if key == Key::Delete {
                    Key::Backspace
                } else {
                    key
                };
                let _ = pass::update(p, pass::Msg::Key(key, pass::By::Hardware), cx);
                match p.last() {
                    pass::Last::Typed => self.error = None,
                    pass::Last::Refused(_) => {
                        self.error = Some(Text::of(EN.passphrase_ascii_only));
                    }
                    pass::Last::Enter => return Typed::Compare,
                    pass::Last::Escape => return Typed::Close,
                    pass::Last::Nothing | pass::Last::Moved | pass::Last::Ignored => {}
                }
                Typed::Nothing
            }
        }
    }

    /// Word `k` (the place from 1) differs, as `line` says: the words before it stay and typing
    /// resumes at it.
    pub fn wrong(&mut self, k: usize, line: Text, cx: &Ctx<'_>) {
        if let Into::Words(g) = &mut self.into {
            let at = g.language_at();
            let kept: Vec<u16> = match g.take_indices() {
                Ok(idx) => idx
                    .as_slice()
                    .iter()
                    .copied()
                    .take(k.saturating_sub(1))
                    .collect(),
                Err(_) => Vec::new(),
            };
            let _ = grid::update(g, grid::Msg::Clear, cx);
            let _ = grid::update(g, grid::Msg::Put(at, kept), cx);
        }
        self.error = Some(line);
    }
}

/// Words typed back and the passphrase typed back.
impl AtLock for Into {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: match self {
                Into::Words(g) => g.holds_any(),
                Into::Passphrase(p) => p.holds_any(),
            },
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {
        match self {
            Into::Words(g) => AtLock::hide(g),
            Into::Passphrase(p) => AtLock::hide(p),
        }
    }

    fn stick_arrived(&mut self) {
        match self {
            Into::Words(g) => AtLock::stick_arrived(g),
            Into::Passphrase(p) => AtLock::stick_arrived(p),
        }
    }

    fn at_lock(&mut self) {
        match self {
            Into::Words(g) => AtLock::at_lock(g),
            Into::Passphrase(p) => AtLock::at_lock(p),
        }
    }
}

mod scanned;

pub use scanned::{Scanned, scanned};

#[cfg(test)]
mod tests;
