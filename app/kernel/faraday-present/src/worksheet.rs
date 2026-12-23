//! A codex32 worksheet's characters: Make codex32 shares and Check a string draw them from here.

/// A symbol's character, lower case, from a masked scan of the whole alphabet.
#[must_use]
pub fn char_of(v: u8) -> char {
    char::from(faraday_bip::codex32::symbol_char(v & 31))
}
