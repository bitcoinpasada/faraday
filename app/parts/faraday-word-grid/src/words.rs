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
