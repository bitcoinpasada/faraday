//! Electrum's own seed words, Electrum 2.0 and later (`docs/INTEROP.md`
//! §5, Electrum seed words; `docs/KEY-FORMS.md` §8).
//!
//! What Electrum's `electrum/mnemonic.py` computes, written from it: the
//! normalisation its words and its extension both go through
//! ([`normalize`], Electrum's `normalize_text`), the seed type the words'
//! seed version names ([`seed_type`], Electrum's `calc_seed_type`), and the
//! stretch of the words and the extension into the 64-byte seed BIP-32
//! takes ([`seed`], Electrum's `mnemonic_to_seed`). Faraday reads the
//! standard and the segwit types; a pre-2.0 ("old") seed and a 2FA seed are
//! told apart as Electrum tells them and refused.
#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

use crate::wordlists::{electrum_old, english};
use faraday_crypto::work::Compute;
use faraday_crypto::{Secret, hmac_sha512, pbkdf2_hmac_sha512};
use faraday_text::Text;

/// The word counts Faraday takes an Electrum seed at: Electrum 2.0 and
/// later make 12 or 13 words.
pub const WORD_COUNTS: [u8; 2] = [12, 13];

/// PBKDF2 rounds of Electrum's stretch.
pub const ROUNDS: u32 = 2048;

/// The type of an Electrum seed Faraday reads, from its seed version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedType {
    /// Seed version `01`: a standard wallet, `pkh` at the master.
    Standard,
    /// Seed version `100`: a segwit wallet, `wpkh` at `m/0'`.
    Segwit,
}

/// Why words are not an Electrum seed Faraday reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// A pre-2.0 seed, which Electrum tells by its old list (or as hex).
    Old,
    /// A 2FA seed (seed version `101` or `102`).
    TwoFactor,
    /// Not an Electrum seed at all.
    NotElectrum,
}

/// The blocks Electrum counts as CJK (`CJK_INTERVALS` in its
/// `mnemonic.py`): a space between two of their characters is removed.
const CJK: [(u32, u32); 29] = [
    (0x4E00, 0x9FFF),
    (0x3400, 0x4DBF),
    (0x20000, 0x2A6DF),
    (0x2A700, 0x2B73F),
    (0x2B740, 0x2B81F),
    (0xF900, 0xFAFF),
    (0x2F800, 0x2FA1D),
    (0x3190, 0x319F),
    (0x2E80, 0x2EFF),
    (0x2F00, 0x2FDF),
    (0x31C0, 0x31EF),
    (0x2FF0, 0x2FFF),
    (0xE0100, 0xE01EF),
    (0x3100, 0x312F),
    (0x31A0, 0x31BF),
    (0xFF00, 0xFFEF),
    (0x3040, 0x309F),
    (0x30A0, 0x30FF),
    (0x31F0, 0x31FF),
    (0x1B000, 0x1B0FF),
    (0xAC00, 0xD7AF),
    (0x1100, 0x11FF),
    (0xA960, 0xA97F),
    (0xD7B0, 0xD7FF),
    (0x3130, 0x318F),
    (0xA4D0, 0xA4FF),
    (0x16F00, 0x16F9F),
    (0xA000, 0xA48F),
    (0xA490, 0xA4CF),
];

fn is_cjk(ch: char) -> bool {
    let n = u32::from(ch);
    CJK.iter().any(|&(lo, hi)| lo <= n && n <= hi)
}

/// Python's `str.isspace`, which `str.split()` splits on: Unicode's white
/// space and the four separators U+001C to U+001F.
fn is_space(ch: char) -> bool {
    ch.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&ch)
}

/// Whether `ch` is cased (Unicode's `Cased`, as Python's `str.lower`
/// reads it for a final sigma): a letter with a case.
fn is_cased(ch: char) -> bool {
    ch.is_lowercase() || ch.is_uppercase() || ch.to_lowercase().ne(ch.to_uppercase()) // public text: a character's case
}

/// Whether `ch` is skipped looking for a cased letter around a sigma
/// (Unicode's `Case_Ignorable`): a combining mark, or one of the marks
/// written inside a word.
fn is_case_ignorable(ch: char) -> bool {
    use unicode_normalization::char::canonical_combining_class;
    canonical_combining_class(ch) != 0
        || matches!(
            ch,
            '\'' | '.' | ':' | '^' | '`' | '\u{ad}' | '\u{b7}' | '\u{2018}' | '\u{2019}'
        )
}

/// Python's `str.lower`: each character to its lower case, and a capital
/// sigma that ends a word to `ς` (Unicode's Final_Sigma), as Python does.
fn lowercase(s: &str) -> Text {
    let mut out = Text::with_room(s.len());
    for (i, ch) in s.char_indices() {
        if ch == '\u{3a3}' {
            let before = s[..i]
                .chars()
                .rev()
                .find(|b| !is_case_ignorable(*b))
                .is_some_and(is_cased);
            let after = s[i + ch.len_utf8()..]
                .chars()
                .find(|a| !is_case_ignorable(*a))
                .is_some_and(is_cased);
            out.push(if before && !after {
                '\u{3c2}'
            } else {
                '\u{3c3}'
            });
            continue;
        }
        let lowered = ch.to_lowercase(); // public text: a char's case
        for l in lowered {
            out.push(l);
        }
    }
    out
}

/// Electrum's `normalize_text`: Unicode NFKD, lower case, combining marks
/// removed, each run of white space made one space and both ends trimmed,
/// and a space between two CJK characters removed. Applied to the whole
/// text at once, never character by character.
pub fn normalize(text: &str) -> Text {
    use unicode_normalization::UnicodeNormalization;
    use unicode_normalization::char::canonical_combining_class;
    let mut nfkd = Text::with_room(text.len());
    for ch in text.nfkd() {
        nfkd.push(ch);
    }
    let lower = lowercase(nfkd.as_str());
    let mut out = Text::with_room(lower.len());
    let mut last: Option<char> = None;
    let mut gap = false;
    for ch in lower.as_str().chars() {
        if canonical_combining_class(ch) != 0 {
            continue;
        }
        if is_space(ch) {
            gap = last.is_some();
            continue;
        }
        if gap && !last.is_some_and(|l| is_cjk(l) && is_cjk(ch)) {
            out.push(' ');
        }
        gap = false;
        out.push(ch);
        last = Some(ch);
    }
    out
}

/// Whether normalised `text` reads as Python's `bytes.fromhex` reads it, to
/// 16 or 32 bytes: the hex half of Electrum's `is_old_seed`.
fn is_old_hex(text: &str) -> bool {
    let mut bytes = 0usize;
    let mut chars = text.chars();
    while let Some(hi) = chars
        .by_ref()
        .find(|ch| !ch.is_ascii_whitespace() && *ch != '\u{b}')
    {
        let lo = chars.next();
        if !hi.is_ascii_hexdigit() || !lo.is_some_and(|l| l.is_ascii_hexdigit()) {
            return false;
        }
        bytes += 1;
    }
    bytes == 16 || bytes == 32
}

/// Electrum's `is_old_seed` on normalised text: 12 or 24 words all of its
/// old list, or 16 or 32 bytes in hex.
fn is_old(text: &str) -> bool {
    let mut count = 0usize;
    let mut all_old = true;
    for w in text.split(' ').filter(|w| !w.is_empty()) {
        count += 1;
        all_old &= electrum_old::WORDS.contains(&w);
    }
    (all_old && (count == 12 || count == 24)) || is_old_hex(text)
}

/// The seed type Electrum's `calc_seed_type` gives `words`, as typed: a
/// pre-2.0 seed first, then the seed version, the hex of HMAC-SHA512 under
/// the key "Seed version" of the normalised words: `01` standard, `100`
/// segwit, `101` 2FA (at 12 words, or 20 and more) and `102` 2FA segwit.
pub fn seed_type(words: &str) -> Result<SeedType, Error> {
    let count = words.split(is_space).filter(|w| !w.is_empty()).count();
    let text = normalize(words);
    if is_old(text.as_str()) {
        return Err(Error::Old);
    }
    let mac = Secret::new(hmac_sha512(b"Seed version", text.as_str().as_bytes()));
    let (first, second) = (mac.expose()[0], mac.expose()[1] >> 4);
    match (first, second) {
        (0x01, _) => Ok(SeedType::Standard),
        (0x10, 0) => Ok(SeedType::Segwit),
        (0x10, 1) if count == 12 || count >= 20 => Err(Error::TwoFactor),
        (0x10, 2) => Err(Error::TwoFactor),
        _ => Err(Error::NotElectrum),
    }
}

/// Costs a PBKDF2-HMAC-SHA512 of [`ROUNDS`] rounds. Electrum's
/// `mnemonic_to_seed`: the normalised words stretched under the salt
/// "electrum" and the normalised extension, into the 64 bytes BIP-32 takes
/// as its seed. It does not check the seed type: [`seed_type`] does.
pub fn seed(c: &Compute, words: &str, extension: &str) -> Secret<[u8; 64]> {
    let text = normalize(words);
    let ext = normalize(extension);
    let mut salt = Text::with_room(8 + ext.len());
    salt.push_str("electrum");
    salt.push_str(ext.as_str());
    let mut out = Secret::new([0u8; 64]);
    pbkdf2_hmac_sha512(
        c,
        text.as_str().as_bytes(),
        salt.as_str().as_bytes(),
        ROUNDS,
        out.expose_mut(),
    );
    out
}

/// The sentence of `words`, each a word of the English list as the list
/// spells it, one space between each: what [`seed_type`] and [`seed`] take
/// from the word grid. `None` when a word is not on the list: Electrum's
/// words are typed on its English list alone (`docs/KEY-FORMS.md` §8.1).
pub fn sentence(words: &str) -> Option<Text> {
    let mut out = Text::with_room(words.len());
    for (i, word) in words.split_whitespace().enumerate() {
        if !english::WORDS.contains(&word) {
            return None;
        }
        if i > 0 {
            out.push(' ');
        }
        out.push_str(word);
    }
    Some(out)
}
