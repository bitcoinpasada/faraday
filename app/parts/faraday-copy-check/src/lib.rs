//! A copy of a seed by hand is checked by its form: the words are typed back, a SeedQR is
//! scanned. The typed check and the rules for the SeedQR the copy was drawn from
//! (`main`'s `copy_check.rs`). The words are typed through the word grid part, a passphrase
//! on paper through the passphrase field, and a value of a backup typed back whole through a
//! text of its own; each is held in a wiping type and gone when the check is dropped or locked.
//! The presses that open, type into and compare the check are the wallet backup's. An application
//! part, so that the wallet backup and the seed checks hold one check (01 Rule A1); the copy grid's
//! mark, which the kit's grid counts, stays with the feature that draws it.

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
    /// The passphrase or the value typed is compared.
    Compare,
    /// The words typed are compared once the last is taken.
    Words,
}

/// The scans without a match after which Keep the words only moves to the item's foot.
pub const MISSES: u8 = 3;

/// The last mark on a SeedQR grid copied by hand: block 35 of the largest, 29 by 29 (six blocks a
/// side); a smaller grid's last is less, and [`pin_on`] keeps the mark on it.
pub const PIN_MAX: usize = 35;

/// The side of the SeedQR of a seed of `words` words, standard or compact: 25 or 29 squares
/// standard, 21 or 25 compact.
#[must_use]
pub fn seedqr_side(words: u8, compact: bool) -> usize {
    match (words > 12, compact) {
        (false, false) | (true, true) => 25,
        (true, false) => 29,
        (false, true) => 21,
    }
}

/// Whether `key` moves the copy grid's mark on a copy item: Up and Down always, Left and Right
/// only block by block (not in rows mode).
#[must_use]
pub fn copy_key(on_copy_item: bool, rows: bool, key: Key) -> bool {
    on_copy_item && (matches!(key, Key::Up | Key::Down) || !rows)
}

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
    /// Any printable value typed back whole.
    Value(SecretText),
}

/// The typed check of a copy of the words, of a passphrase on paper or of a value, while it is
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
    /// The check is of this Seed XOR part, by place, not of the seed.
    #[lock(public)]
    part: Option<usize>,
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
            part: None,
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
            part: None,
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
            part: None,
        }
    }

    /// A check of a passphrase on paper, typed back whole, with nothing typed.
    #[must_use]
    pub fn passphrase() -> WordCheck {
        WordCheck {
            into: Into::Passphrase(pass::State::new(pass::Kind::Bip39, pass::Where::CopyCheck)),
            error: None,
            count: 0,
            part: None,
        }
    }

    /// A check of any printable value typed back whole, with nothing typed.
    #[must_use]
    pub fn value() -> WordCheck {
        WordCheck {
            into: Into::Value(SecretText::new()),
            error: None,
            count: 0,
            part: None,
        }
    }

    /// The check is of Seed XOR part `k`.
    pub fn of_part(&mut self, k: usize) {
        self.part = Some(k);
    }

    /// The Seed XOR part checked, by place.
    #[must_use]
    pub fn part(&self) -> Option<usize> {
        self.part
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
            Into::Passphrase(_) | Into::Value(_) => None,
        }
    }

    /// The word grid, to give it a press (a list or a candidate).
    pub fn grid_mut(&mut self) -> Option<&mut grid::State> {
        match &mut self.into {
            Into::Words(g) => Some(g),
            Into::Passphrase(_) | Into::Value(_) => None,
        }
    }

    /// The passphrase field, for a check of a passphrase on paper: what its owner draws.
    #[must_use]
    pub fn pass(&self) -> Option<&pass::State> {
        match &self.into {
            Into::Passphrase(p) => Some(p),
            Into::Words(_) | Into::Value(_) => None,
        }
    }

    /// A press on the passphrase field of a check of a passphrase on paper (its box, its eye, its
    /// caret); nothing on any other check.
    pub fn pass_press(&mut self, press: pass::Press, cx: &Ctx<'_>) {
        if let Into::Passphrase(p) = &mut self.into {
            let _ = pass::update(p, pass::Msg::Press(press), cx);
        }
    }

    /// What is typed back whole: the passphrase or the value; empty for the words.
    #[must_use]
    pub fn whole(&self) -> SecretText {
        match &self.into {
            Into::Passphrase(p) => p.job_copy(),
            Into::Value(v) => SecretText::of(v.as_str()),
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
            Into::Passphrase(_) | Into::Value(_) => 0,
        }
    }

    /// Whether anything is typed.
    #[must_use]
    pub fn holds_any(&self) -> bool {
        match &self.into {
            Into::Words(g) => g.holds_any(),
            Into::Passphrase(p) => p.holds_any(),
            Into::Value(v) => !v.is_empty(),
        }
    }

    /// One key typed into the check: the words go through the word grid, with a word's four-digit
    /// number accepted, a passphrase into its field, a value as printable ASCII.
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
            Into::Value(v) => {
                match key {
                    // A value checked here is printable ASCII with no limit on its length: a copy
                    // of a backup, not a passphrase.
                    Key::Char(ch) if (' '..='~').contains(&ch) => {
                        v.push(ch);
                        self.error = None;
                    }
                    // Anything else is refused, and the check says so.
                    Key::Char(ch) if !ch.is_control() => {
                        self.error = Some(Text::of(EN.passphrase_ascii_only));
                    }
                    Key::Backspace | Key::Delete => {
                        v.pop();
                        self.error = None;
                    }
                    Key::Enter => return Typed::Compare,
                    Key::Escape => return Typed::Close,
                    _ => {}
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

/// Words typed back, the passphrase typed back and a value typed back whole.
impl AtLock for Into {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: match self {
                Into::Words(g) => g.holds_any(),
                Into::Passphrase(p) => p.holds_any(),
                Into::Value(v) => !v.is_empty(),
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
            Into::Value(_) => {}
        }
    }

    fn stick_arrived(&mut self) {
        match self {
            Into::Words(g) => AtLock::stick_arrived(g),
            Into::Passphrase(p) => AtLock::stick_arrived(p),
            Into::Value(_) => {}
        }
    }

    fn at_lock(&mut self) {
        match self {
            Into::Words(g) => AtLock::at_lock(g),
            Into::Passphrase(p) => AtLock::at_lock(p),
            Into::Value(v) => v.clear(),
        }
    }
}

mod scanned;

pub use scanned::{Scanned, scanned};

#[cfg(test)]
mod tests;
