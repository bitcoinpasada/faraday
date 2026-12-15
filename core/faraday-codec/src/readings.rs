//! The text a file's bytes may be, in every common form (`docs/SECURITY-MODEL.md`, "What counts
//! as secret text"): a byte-order mark dropped, UTF-16 in either order decoded, bytes that are
//! not UTF-8 read as Latin-1 and with each stray byte made a space, and each of these, the bytes
//! as UTF-8 among them, in lower case. A reader that looks for a secret in a file reads each one,
//! so a seed file another tool saved is found whatever form it took. [`reads_as_text`] says
//! whether the bytes read as text at all: bytes that do not need the person's hold to leave.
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

/// The decoded forms of `bytes`, each a whole reading of the file: without a byte-order mark, as
/// UTF-16, or, for bytes that are not UTF-8, as Latin-1 and with stray bytes as spaces. Bytes
/// that are UTF-8 as they are give none.
fn decoded(bytes: &[u8]) -> Vec<Text> {
    if let Some(rest) = bytes.strip_prefix(&UTF8_BOM) {
        return match core::str::from_utf8(rest) {
            Ok(t) => alloc::vec![Text::of(t)],
            Err(_) => alloc::vec![stray_as_spaces(rest), from_latin1(rest)],
        };
    }
    if let Some((order, rest)) = utf16(bytes) {
        return alloc::vec![from_utf16(order, rest)];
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

/// Printable text: no control character but a line break or a tab.
fn printable(text: &str) -> bool {
    text.chars()
        .all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
}

/// Whether `bytes` read as text in one of the forms [`readings`] decodes: UTF-8 (a byte-order mark
/// dropped), UTF-16 of either order or Latin-1, with no control character but a line break or a
/// tab. No bytes read as text. Bytes that read as none of these are no text this can look into:
/// a file of them needs the person's hold to leave.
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
}
