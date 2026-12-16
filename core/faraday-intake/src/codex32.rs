//! What a codex32 string says of itself (BIP 93): its header read
//! through `faraday_bip::codex32::Codex32`'s accessors, never by the
//! place of a character, and only once the whole string is checked.

use faraday_bip::codex32::{Codex32, charval};

/// A codex32 string's header: what set it is of and which string of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// The threshold: 0 for a secret never split, else 2 to 9.
    pub threshold: u8,
    /// The four-character identifier, lowercase.
    pub identifier: [u8; 4],
    /// The share index, as its value (the secret's `s` is 16).
    pub index: usize,
    /// Whether the string is the secret rather than a share of it.
    pub secret: bool,
}

/// Costs a BIP 93 checksum over the string. A codex32 string, every rule
/// BIP 93 states checked; `None` for any other text.
pub fn read(text: &str) -> Option<Codex32> {
    Codex32::parse(text).ok()
}

/// Costs what [`read`] costs. A line given as a codex32 string, read; or
/// why it is none. As given, not lowercased: BIP 93 refuses a string in
/// mixed case.
pub fn share(text: &str) -> Result<Codex32, faraday_bip::codex32::Error> {
    Codex32::parse(text.trim())
}

/// Costs what [`read`] costs. The header of a codex32 string, once the
/// whole string is one; `None` for any other text, a string whose
/// checksum fails included.
pub fn header(text: &str) -> Option<Header> {
    let s = read(text)?;
    Some(Header {
        threshold: s.threshold(),
        identifier: s.identifier(),
        index: usize::from(charval(s.share_index())?),
        secret: s.is_secret(),
    })
}

/// Costs what [`read`] costs. The share index of a codex32 string, as its
/// value; `None` for any other text.
pub fn index_of(text: &str) -> Option<usize> {
    header(text).map(|h| h.index)
}

/// Costs what [`read`] costs. Whether `text` is a codex32 secret (index
/// `s`), not a share of one.
pub fn is_secret(text: &str) -> bool {
    header(text).is_some_and(|h| h.secret)
}
