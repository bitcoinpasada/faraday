//! The text a file's bytes may be, in every common form (`docs/SECURITY-MODEL.md`, "What counts
//! as secret text"): a byte-order mark dropped, UTF-16 in either order decoded, bytes that are
//! not UTF-8 read as Latin-1 and with each stray byte made a space, and each of these, the bytes
//! as UTF-8 among them, in lower case. A reader that looks for a secret in a file reads each one,
//! so a seed file another tool saved is found whatever form it took. UTF-16 is told by a mark or
//! by a zero byte or two, which any bytes may have, so it is one more reading and never the only
//! one. [`reads_as_text`] says whether the bytes read as text at all: bytes that do not need the
//! person's hold to leave.
//!
//! Each reading is built in wiping room ([`Text`]): what the bytes hold may be a seed.

use alloc::vec::Vec;
use faraday_text::Text;

/// UTF-8's byte-order mark.
const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// The order of a UTF-16 text's bytes.
#[derive(Clone, Copy)]
enum Order {
    Little,
    Big,
}

/// The UTF-16 text's order: by its byte-order mark, which is dropped, or, with none, by where its
/// zero bytes fall (the high byte of a Latin letter, a digit or a space). Text of more than one
/// byte order's zeros at both places is no UTF-16 this reads: a binary file has zeros at both.
fn utf16(bytes: &[u8]) -> Option<(Order, &[u8])> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return Some((Order::Little, rest));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return Some((Order::Big, rest));
    }
    if bytes.len() < 2 || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let (mut even, mut odd) = (0usize, 0usize);
    for pair in bytes.chunks_exact(2) {
        even += usize::from(pair[0] == 0);
        odd += usize::from(pair[1] == 0);
    }
    if odd > 2 * even {
        Some((Order::Little, bytes))
    } else if even > 2 * odd {
        Some((Order::Big, bytes))
    } else {
        None
    }
}

/// UTF-16 bytes decoded, a lone surrogate made a space and an odd last byte dropped.
fn from_utf16(order: Order, bytes: &[u8]) -> Text {
    let units = bytes.chunks_exact(2).map(|p| match order {
        Order::Little => u16::from_le_bytes([p[0], p[1]]),
        Order::Big => u16::from_be_bytes([p[0], p[1]]),
    });
    let mut out = Text::with_room(bytes.len());
    for ch in char::decode_utf16(units) {
        out.push(ch.unwrap_or(' '));
    }
    out
}

/// Bytes read as Latin-1 (ISO 8859-1): each byte the character of its number.
fn from_latin1(bytes: &[u8]) -> Text {
    let mut out = Text::with_room(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(b));
    }
    out
}

/// Bytes read as UTF-8 with each byte that is not made a space, so one stray byte in otherwise
/// UTF-8 text does not hide the words beside it.
fn stray_as_spaces(bytes: &[u8]) -> Text {
    let mut out = Text::with_room(bytes.len());
    for chunk in bytes.utf8_chunks() {
        for ch in chunk.valid().chars() {
            out.push(ch);
        }
        if !chunk.invalid().is_empty() {
            out.push(' ');
        }
    }
    out
}

/// The text in lower case, when it has a capital: `None` when it is the same.
fn folded(text: &str) -> Option<Text> {
    if !text.chars().any(char::is_uppercase) {
        return None;
    }
    let mut out = Text::with_room(text.len());
    for ch in text.chars().flat_map(char::to_lowercase) {
        out.push(ch);
    }
    Some(out)
}

/// The text with each control character but a line break or a tab made a space: the odd bytes
/// before a text are no part of its first word and no words of their own.
fn controls_as_spaces(text: &str) -> Text {
    let mut out = Text::with_room(text.len());
    for ch in text.chars() {
        out.push(if printable_char(ch) { ch } else { ' ' });
    }
    out
}

/// The decoded forms of `bytes`, each a whole reading of the file: without a byte-order mark, as
/// UTF-16, or, for bytes that are not UTF-8, as Latin-1 and with stray bytes as spaces. Bytes that
/// may be UTF-16 are read byte for byte as well, their mark dropped and control characters made
/// spaces: what looked like UTF-16 may be a few odd bytes before a plain text. Bytes that are
/// UTF-8 as they are, and no UTF-16, give none.
fn decoded(bytes: &[u8]) -> Vec<Text> {
    if let Some(rest) = bytes.strip_prefix(&UTF8_BOM) {
        return match core::str::from_utf8(rest) {
            Ok(t) => alloc::vec![Text::of(t)],
            Err(_) => alloc::vec![stray_as_spaces(rest), from_latin1(rest)],
        };
    }
    if let Some((order, rest)) = utf16(bytes) {
        let mut out = alloc::vec![from_utf16(order, rest)];
        out.append(&mut byte_for_byte(rest));
        return out;
    }
    if core::str::from_utf8(bytes).is_ok() {
        return Vec::new();
    }
    alloc::vec![stray_as_spaces(bytes), from_latin1(bytes)]
}

/// Every reading of `bytes` as text besides the bytes as UTF-8 themselves: the decoded forms (a
/// byte-order mark dropped, UTF-16 of either order, Latin-1, stray bytes as spaces) and each
/// reading, the UTF-8 one too, in lower case where it has a capital. Linear in the length of
/// `bytes`, a few passes.
pub fn readings(bytes: &[u8]) -> Vec<Text> {
    let mut out = decoded(bytes);
    let mut low: Vec<Text> = out.iter().filter_map(|t| folded(t.as_str())).collect();
    if let Ok(t) = core::str::from_utf8(bytes)
        && let Some(f) = folded(t)
    {
        low.push(f);
    }
    out.append(&mut low);
    out
}

/// No control character, a line break and a tab aside.
fn printable_char(c: char) -> bool {
    !c.is_control() || matches!(c, '\n' | '\r' | '\t')
}

/// Printable text: no control character but a line break or a tab.
fn printable(text: &str) -> bool {
    text.chars().all(printable_char)
}

/// The fewest bytes of a secret's text that is looked for among other bytes: a Nostr key cut short;
/// a seed's words, a share and any other key are longer.
const PLAIN_RUN: usize = 26;

/// Whether a stretch of `bytes`, read byte for byte, is plain text long enough to be a secret's:
/// UTF-8 or Latin-1 letters with no control character among them. It says that the bytes are worth
/// a search, and no more: a rule of `═` or a row of kana in UTF-16 is such a stretch too.
fn holds_plain_text(bytes: &[u8]) -> bool {
    let mut run = 0usize;
    for chunk in bytes.utf8_chunks() {
        for ch in chunk.valid().chars() {
            run = if printable_char(ch) {
                run + ch.len_utf8()
            } else {
                0
            };
            if run >= PLAIN_RUN {
                return true;
            }
        }
        if !chunk.invalid().is_empty() {
            // A Latin-1 letter with an accent, on its own among UTF-8.
            let letter = matches!(chunk.invalid(), [0xC0..=0xFF]);
            run = if letter { run + 1 } else { 0 };
        }
    }
    run >= PLAIN_RUN
}

/// The bytes read byte for byte, control characters made spaces: as UTF-8 with stray bytes as
/// spaces, and as Latin-1 where they are not UTF-8.
fn byte_for_byte(bytes: &[u8]) -> Vec<Text> {
    let mut out = alloc::vec![controls_as_spaces(stray_as_spaces(bytes).as_str())];
    if core::str::from_utf8(bytes).is_err() {
        out.push(controls_as_spaces(from_latin1(bytes).as_str()));
    }
    out
}

/// What may be a plain text among other bytes: `bytes` read byte for byte where they are not plain
/// text as a whole (they may be UTF-16, or read as no text) and hold a stretch of it long enough to
/// be a secret's. A reader looks for a secret in it, beside whatever else stands there; that there
/// is one says nothing of the file. None for any other bytes. Linear in the length of `bytes`.
pub fn plain_among(bytes: &[u8]) -> Vec<Text> {
    let rest = match utf16(bytes) {
        Some((_, rest)) => rest,
        None if reads_as_text(bytes) => return Vec::new(),
        None => bytes.strip_prefix(&UTF8_BOM).unwrap_or(bytes),
    };
    if holds_plain_text(rest) {
        byte_for_byte(rest)
    } else {
        Vec::new()
    }
}

/// Whether `bytes` read as text in one of the forms [`readings`] decodes: UTF-8 (a byte-order mark
/// dropped), UTF-16 of either order or Latin-1, with no control character but a line break or a
/// tab. No bytes read as text. Bytes that read as none of these are no text this can look into:
/// a file of them needs the person's hold to leave. Bytes that pass for UTF-16 may be a plain text
/// behind a few odd bytes: [`plain_among`] gives that text.
pub fn reads_as_text(bytes: &[u8]) -> bool {
    let bare = bytes.strip_prefix(&UTF8_BOM).unwrap_or(bytes);
    if core::str::from_utf8(bare).is_ok_and(printable) {
        return true;
    }
    if let Some((order, rest)) = utf16(bytes) {
        return printable(from_utf16(order, rest).as_str());
    }
    core::str::from_utf8(bare).is_err() && printable(from_latin1(bare).as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A file's text is read in every common form: without its byte-order mark, as UTF-16 of either order, as Latin-1 and in lower case.
    /// Regression: Only lower-case UTF-8 was read, so a seed file in another form read as no secret.
    /// Owner: domain
    #[test]
    fn each_common_form_is_read() {
        let has = |bytes: &[u8], want: &str| readings(bytes).iter().any(|t| t.as_str() == want);
        assert!(has(b"\xEF\xBB\xBFabandon", "abandon"));
        assert!(has(b"\xFF\xFEa\0b\0", "ab"));
        assert!(has(b"\xFE\xFF\0a\0b", "ab"));
        assert!(has(b"a\0b\0", "ab"));
        assert!(has(b"\0a\0b", "ab"));
        assert!(has(b"\xe1baco", "\u{e1}baco"));
        assert!(has(b"\xc1baco", "\u{e1}baco"));
        assert!(has(b"Abandon", "abandon"));
        assert!(has(b"abandon\xFF about", "abandon  about"));
        assert!(readings(b"plain note").is_empty());
    }

    /// Invariant: Text in any of the forms reads as text; bytes with control characters in every form do not.
    /// Regression: Bytes that read as no text were let out as plain text, unread.
    /// Owner: domain
    #[test]
    fn only_text_reads_as_text() {
        assert!(reads_as_text(b"a note\n"));
        assert!(reads_as_text(b""));
        assert!(reads_as_text(b"\xEF\xBB\xBFnote"));
        assert!(reads_as_text(b"\xFF\xFEn\0o\0"));
        assert!(reads_as_text(b"caf\xe9"));
        assert!(!reads_as_text(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\x01"));
        assert!(!reads_as_text(b"\x00\x01\x02\x03\x80\x81"));
        assert!(!reads_as_text(b"a\x01b"));
    }

    /// BIP-39's published vector for the entropy `00` × 16, in English and in Spanish, where a letter
    /// with an accent begins each word.
    const SEED: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    const SEED_SPANISH: &str = "\u{e1}baco \u{e1}baco \u{e1}baco \u{e1}baco \u{e1}baco \u{e1}baco \u{e1}baco \u{e1}baco \u{e1}baco \u{e1}baco \u{e1}baco abierto";

    fn utf16_bytes(text: &str, order: Order) -> Vec<u8> {
        text.encode_utf16()
            .flat_map(|unit| match order {
                Order::Little => unit.to_le_bytes(),
                Order::Big => unit.to_be_bytes(),
            })
            .collect()
    }

    /// Invariant: A plain text behind a few odd bytes or a UTF-16 mark it does not follow is given to be searched, as itself: with a zero byte at an even place or an odd one, of odd length and even, in UTF-8 and in Latin-1, a line break or two in it.
    /// Regression: One zero byte made a whole file UTF-16 and nothing else, so a seed behind the bytes 00 FF 01 20 was read as other characters and passed for public text.
    /// Owner: domain
    #[test]
    fn a_plain_seed_behind_odd_bytes_is_given_as_itself() {
        let latin1: Vec<u8> = SEED_SPANISH
            .chars()
            .map(|c| u8::try_from(u32::from(c)).expect("a Latin-1 letter"))
            .collect();
        let bodies = [
            (SEED.as_bytes().to_vec(), SEED.to_owned()),
            (SEED.replace(' ', "\n").into_bytes(), SEED.to_owned()),
            (SEED_SPANISH.as_bytes().to_vec(), SEED_SPANISH.to_owned()),
            (latin1, SEED_SPANISH.to_owned()),
        ];
        let before: [&[u8]; 8] = [
            &[0x00, 0xFF, 0x01, b' '],
            &[0xFF, 0x00, 0x01, b' '],
            &[0x00, 0xFF, b' '],
            &[0x00, 0x01, b' '],
            &[0xFF, 0xFE],
            &[0xFE, 0xFF],
            &[0xFF, 0xFE, 0x00, 0x01, b' '],
            &[0xFE, 0xFF, 0x01, 0x00],
        ];
        for (body, words) in &bodies {
            for odd in before {
                for end in ["", "\n"] {
                    let file = [odd, body.as_slice(), end.as_bytes()].concat();
                    // The words stand in a row, with nothing stuck to the first.
                    let words: Vec<&str> = words.split(' ').collect();
                    let has = |t: &Text| {
                        let read: Vec<&str> = t.as_str().split_whitespace().collect();
                        read.windows(words.len()).any(|w| w == words)
                    };
                    assert!(
                        plain_among(&file).iter().any(has),
                        "{odd:x?} before {words:?}"
                    );
                    // A file that is UTF-16 by its look is read so and byte for byte.
                    if utf16(&file).is_some() {
                        assert!(readings(&file).iter().any(has), "{odd:x?} before {words:?}");
                    }
                }
            }
        }
        // A plain seed another tool wrote at the end of a UTF-16 note.
        let mut note = [
            &[0xFF, 0xFE][..],
            &utf16_bytes("My notes\r\n", Order::Little),
        ]
        .concat();
        note.extend_from_slice(SEED.as_bytes());
        assert!(
            plain_among(&note)
                .iter()
                .any(|t| t.as_str().ends_with(SEED))
        );
        // A plain text is read as itself and has none among other bytes.
        assert!(plain_among(SEED.as_bytes()).is_empty());
        assert!(plain_among(b"Caf\xe9 cr\xe8me, deux sucres et du lait froid.").is_empty());
    }

    /// Invariant: A file that is UTF-16 in either order reads as its text and as text, with a mark whatever its script (Latin, Cyrillic, Chinese, Japanese and Korean letters), and without one in the scripts whose letters or spaces have zero bytes: a seed, a descriptor, a note.
    /// Regression: A stretch of printable bytes as long as a seed's words made a file no text, so a UTF-16 note with a rule of `═` or a row of kana was taken for a secret.
    /// Owner: domain
    #[test]
    fn a_real_utf16_file_reads_as_its_text() {
        for text in [
            SEED,
            "wpkh([3442193e/84h/0h/0h]xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8/<0;1>/*)\r\n",
            "Watch only. The key is in the safe, 00112233445566778899aabbccddeeff is its hash.\n",
            "\u{41a}\u{43b}\u{44e}\u{447}\u{438} \u{43b}\u{435}\u{436}\u{430}\u{442} \u{432} \u{441}\u{435}\u{439}\u{444}\u{435}, \u{43a}\u{43e}\u{43f}\u{438}\u{44f} \u{443} \u{431}\u{440}\u{430}\u{442}\u{430}.\n",
            "人人生而自由，在尊严和权利上一律平等。他们赋有理性和良心，并应以兄弟关系的精神相对待。\n人人有资格享有本宣言所载的一切权利和自由。\n",
            "すべての人間は、生まれながらにして自由であり、かつ、尊厳と権利とについて平等である。人間は、理性と良心とを授けられており、互いに同胞の精神をもって行動しなければならない。\n",
            // Two printable ASCII bytes to a character, for longer than a seed's words.
            "Watch only. The key is in the safe.\r\n════════════════════════════════════════\r\nBought in 2024.\r\n",
            "あのときはたしかにここにおいたはずなのですがどこにもない。\n",
            "……………………………………………………………………………………\n",
            "모든 인간은 태어날 때부터 자유로우며 그 존엄과 권리에 있어 동등하다. 인간은 천부적으로 이성과 양심을 부여받았으며 서로 형제애의 정신으로 행동하여야 한다.\n",
        ] {
            for (order, mark) in [(Order::Little, [0xFF, 0xFE]), (Order::Big, [0xFE, 0xFF])] {
                let bare = utf16_bytes(text, order);
                let marked = [&mark[..], &bare].concat();
                // With no mark, a text whose letters have no zero byte is not told from other bytes.
                let told = text.chars().all(|c| c < '\u{500}') || text.starts_with("Watch");
                for file in told.then_some(&bare).into_iter().chain([&marked]) {
                    assert!(readings(file).iter().any(|t| t.as_str() == text), "{text}");
                    assert!(reads_as_text(file), "{text}");
                }
            }
        }
    }
}
