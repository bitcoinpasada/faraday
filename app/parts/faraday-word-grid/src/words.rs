//! Words of a list typed on the computer's keyboard into text: the matching of a typed word to the
//! list, Tab's completion, and the one place that handles a key of a Latin list (`main`'s
//! `forms::word_key` and the helpers it uses).

use faraday_bip::bip39::{Language, Typed};
use faraday_bip::slip39;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;

/// What a key did in the words, which the screen it is on acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordKey {
    /// A word, or part of one, was typed or taken back.
    Edited,
    /// Enter.
    Enter,
    /// Escape.
    Escape,
    /// Nothing the entry takes.
    Ignored,
    /// A word given as a number is on no list: the 1-based place of the word.
    NotInList(usize),
}

/// The keys of `typed` as the list's typed form, on a wiping buffer; `None` where there are more
/// than a word has.
fn keys_of(typed: &str) -> Option<Typed> {
    let mut keys = Typed::new();
    for c in typed.chars() {
        if !keys.push(c) {
            return None;
        }
    }
    Some(keys)
}

/// The list's word a typed word is, matched on its ASCII fold.
#[must_use]
pub fn typed_index(lang: Language, typed: &str) -> Option<u16> {
    // The English list is sorted and its typed form is the word itself: a binary search finds the
    // word in 11 comparisons, not 2048.
    if lang == Language::English {
        let (mut lo, mut hi) = (0u16, 2048u16);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match lang.word(mid).cmp(typed) {
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
                core::cmp::Ordering::Equal => return Some(mid),
            }
        }
        return None;
    }
    // The characters go into a wiping buffer sized once; a word has no more keys than that.
    let keys = keys_of(typed)?;
    lang.candidates_typed(keys.as_chars())
        .find(|&i| lang.typed(i).is_some_and(|t| t.same_keys(&keys)))
}

/// The words a typed prefix can still become.
#[must_use]
pub fn typed_candidates(lang: Language, prefix: &str) -> Vec<u16> {
    let Some(keys) = keys_of(prefix) else {
        return Vec::new();
    };
    lang.candidates_typed(keys.as_chars()).collect()
}

/// The typed form of the one word a prefix can still become, for Tab.
#[must_use]
pub fn completion(lang: Language, typed: &str) -> Option<Text> {
    let prefix = typed.rsplit(' ').next().unwrap_or("");
    if prefix.is_empty() {
        return None;
    }
    match typed_candidates(lang, prefix).as_slice() {
        [only] => lang
            .typed(*only)
            .map(|t| t.as_chars().iter().copied().collect()),
        _ => None,
    }
}

/// The one SLIP-39 word a prefix can still become, for Tab: the same rule as [`completion`], over
/// the 1024-word SLIP-39 list instead of a BIP-39 one.
#[must_use]
pub fn slip39_completion(typed: &str) -> Option<Text> {
    let prefix = typed.rsplit(' ').next().unwrap_or("");
    if prefix.is_empty() {
        return None;
    }
    let mut c = slip39::candidates(prefix);
    let only = c.next()?;
    if c.next().is_some() {
        return None;
    }
    Some(Text::of(slip39::word(only)))
}

/// The one word of the list a Latin entry's last word can still become, as it is typed, when it
/// is not that word already.
fn latin_take(typed: &mut SecretText, lang: Language) {
    if let Some(word) = completion(lang, typed) {
        let cut = typed.rfind(' ').map(|i| i + 1).unwrap_or(0);
        typed.truncate(cut);
        typed.push_str(&word);
    }
}

/// Handles one key of a Latin list typed on the computer's keyboard into `typed`: letters; Space
/// and Tab take the word as it is or as the one word its letters can still become; a word typed
/// whole and alone on its prefix is taken at once; Backspace; with `numbers`, a word as its
/// four-digit number. `error` is the last refusal's place: set where a number names no word.
pub fn word_key(typed: &mut SecretText, lang: Language, numbers: bool, key: Key) -> WordKey {
    match key {
        Key::Char(c) if c.is_ascii_alphabetic() => {
            // A number being typed takes no letter.
            if typed
                .rsplit(' ')
                .next()
                .is_some_and(|t| t.bytes().any(|b| b.is_ascii_digit()))
            {
                return WordKey::Ignored;
            }
            typed.push(c.to_ascii_lowercase());
            let last = typed.rsplit(' ').next().unwrap_or("");
            if !last.is_empty() && completion(lang, typed).as_deref() == Some(last) {
                latin_take(typed, lang);
                typed.push(' ');
            }
            WordKey::Edited
        }
        Key::Char(c) if numbers && c.is_ascii_digit() => {
            let cut = typed.rfind(' ').map(|i| i + 1).unwrap_or(0);
            if typed[cut..].bytes().any(|b| b.is_ascii_alphabetic()) {
                return WordKey::Ignored;
            }
            typed.push(c);
            if typed.len() - cut == 4 {
                let number: u16 = typed[cut..].parse().unwrap_or(u16::MAX);
                let at = typed[..cut].split_whitespace().count() + 1;
                typed.truncate(cut);
                match (number < 2048).then(|| lang.typed(number)).flatten() {
                    Some(t) => {
                        typed.push_str(&t.as_chars().iter().copied().collect::<Text>());
                        typed.push(' ');
                    }
                    None => return WordKey::NotInList(at),
                }
            }
            WordKey::Edited
        }
        Key::Char(' ') => {
            if !typed.is_empty() && !typed.ends_with(' ') {
                let last = typed.rsplit(' ').next().unwrap_or("");
                if last.bytes().any(|b| b.is_ascii_digit()) {
                    return WordKey::Ignored;
                }
                if typed_index(lang, last).is_none() {
                    latin_take(typed, lang);
                }
                typed.push(' ');
            }
            WordKey::Edited
        }
        Key::Tab => {
            if completion(lang, typed).is_some() {
                latin_take(typed, lang);
                typed.push(' ');
            }
            WordKey::Edited
        }
        Key::Backspace => {
            typed.pop();
            WordKey::Edited
        }
        Key::Enter => WordKey::Enter,
        Key::Escape => WordKey::Escape,
        _ => WordKey::Ignored,
    }
}

/// The byte index of character `at` of `s` (its length for one past the end).
pub(crate) fn byte_of(s: &str, at: usize) -> usize {
    s.char_indices().nth(at).map_or(s.len(), |(i, _)| i)
}

/// The caret after an edit: `None` at the end of `len` characters.
fn caret_at(len: usize, at: usize) -> Option<usize> {
    (at < len).then_some(at)
}

/// Puts `insert` in place of characters `lo..hi` of `typed`, or takes them out (TEXT-CURSOR): the
/// text after them is held in a wiping buffer while it is spliced back.
fn splice(typed: &mut SecretText, (lo, hi): (usize, usize), insert: Option<char>) {
    let (b_lo, b_hi) = (byte_of(typed, lo), byte_of(typed, hi));
    let tail = SecretText::of(&typed[b_hi..]);
    typed.truncate(b_lo);
    if let Some(c) = insert {
        typed.push(c);
    }
    typed.push_str(&tail);
}

/// Whether character `i` of `typed` is the Space between two places.
fn space(typed: &str, i: usize) -> bool {
    typed.chars().nth(i) == Some(' ')
}

/// One key of a Latin list typed on the computer's keyboard with the caret at `at` (characters
/// into `typed`; `None` at the end, where [`word_key`] handles every key as it always did).
/// Left, Right, Home and End move it; a letter, Space, Backspace and Delete edit at it; no word is
/// completed or taken while it is inside the text, and a number is typed at the end only.
pub fn word_key_at(
    typed: &mut SecretText,
    at: &mut Option<usize>,
    lang: Language,
    numbers: bool,
    key: Key,
) -> WordKey {
    let n = typed.chars().count();
    let off = at.map_or(n, |a| a.min(n));
    match key {
        Key::Left | Key::Right | Key::Home | Key::End | Key::Delete if n == 0 => {
            return WordKey::Ignored;
        }
        Key::Left => *at = caret_at(n, off.saturating_sub(1)),
        Key::Right => *at = caret_at(n, (off + 1).min(n)),
        Key::Home => *at = Some(0),
        Key::End => *at = None,
        Key::Delete => {
            if off < n {
                splice(typed, (off, off + 1), None);
            }
            *at = caret_at(n.saturating_sub(usize::from(off < n)), off);
        }
        _ if off >= n => {
            *at = None;
            return word_key(typed, lang, numbers, key);
        }
        Key::Backspace => {
            // A letter before the caret goes. At a word's first letter the word before is left
            // alone, as on a list's own keyboard: the letters keyboard has no Space to part the
            // two again. An empty place before it is closed, which is how a word placed too many
            // goes; an emptied word keeps its place while the caret is in it.
            let letter = off > 0 && !space(typed, off - 1);
            let after_empty = off > 0 && !space(typed, off) && (off == 1 || space(typed, off - 2));
            if letter || after_empty {
                splice(typed, (off - 1, off), None);
                *at = caret_at(n - 1, off - 1);
            }
        }
        // At a word's end the next word is gone on to, with no place made between them.
        Key::Char(' ') if space(typed, off) && off > 0 && !space(typed, off - 1) => {
            *at = caret_at(n, off + 1);
        }
        // In an empty place there is nothing to end.
        Key::Char(' ') if space(typed, off) => {}
        // At a word's first letter an empty place opens before it, the caret in it, for a word
        // left out.
        Key::Char(' ') if off == 0 || space(typed, off - 1) => {
            splice(typed, (off, off), Some(' '));
            *at = Some(off);
        }
        Key::Char(c) if c.is_ascii_alphabetic() || c == ' ' => {
            splice(typed, (off, off), Some(c.to_ascii_lowercase()));
            *at = caret_at(n + 1, off + 1);
        }
        Key::Enter => return WordKey::Enter,
        Key::Escape => return WordKey::Escape,
        _ => return WordKey::Ignored,
    }
    WordKey::Edited
}

/// The letters that lead to a word of `lang` from the last word of `typed` (the one being typed,
/// as typed, folded to ASCII): every letter where no word is begun, none past a whole word.
#[must_use]
pub fn live_letters(lang: Language, typed: &str) -> Vec<char> {
    let last = typed.rsplit(' ').next().unwrap_or("");
    if last.is_empty() {
        return ('a'..='z').collect();
    }
    let n = last.chars().count();
    let mut out: Vec<char> = Vec::new();
    for i in typed_candidates(lang, last) {
        let next = lang
            .typed(i)
            .and_then(|t| t.as_chars().get(n).copied())
            .map(|c| c.to_ascii_lowercase());
        if let Some(c) = next
            && !out.contains(&c)
        {
            out.push(c);
        }
    }
    out
}
