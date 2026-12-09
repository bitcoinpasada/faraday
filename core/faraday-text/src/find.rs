//! The one matcher of every search box: "bip85", "BIP-85" and "bip 85" find the same.

use crate::Text;

/// `s` as a search sees it: lower case, letters and digits only, one space where words were
/// parted, and no space between a letter and a digit, so "BIP 85" and "bip-85" both read "bip85".
fn folded(s: &str) -> Text {
    let mut out = Text::with_room(s.len());
    // The last letter or digit pushed, and whether a space or other mark has stood since it.
    let mut last: Option<char> = None;
    let mut parted = false;
    for c in s.chars() {
        if c.is_whitespace() {
            parted = true;
            continue;
        }
        if !c.is_alphanumeric() {
            continue;
        }
        if let Some(before) = last
            && parted
            && before.is_numeric() == c.is_numeric()
        {
            out.push(' ');
        }
        for l in c.to_lowercase() {
            out.push(l);
        }
        last = Some(c);
        parted = false;
    }
    out
}

/// Whether every word of `find` is in `text`, case, punctuation and a space between a letter
/// and a digit not counting: "bip85" finds "BIP-85" and "bip 85" does too. A word of nothing
/// but marks counts for nothing, so a `find` with no letter or digit finds everything.
pub fn finds(text: &str, find: &str) -> bool {
    let hay = folded(text);
    find.split_whitespace().all(|word| {
        let word = folded(word);
        word.is_empty() || hay.contains(&*word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A search finds a text by what is typed whatever the case, the marks between its characters, or a space between its letters and digits: "bip85", "BIP-85" and "bip 85" find "BIP-85 child keys" and "BIP 85", and each of the words typed must be there.
    /// Regression: Three searches folded differently, so "bip85" found a tile in one search and not a card or a code in another.
    /// Owner: domain
    #[test]
    fn bip85_bip_dash_85_and_bip_space_85_find_one_another() {
        for text in [
            "BIP-85 child keys",
            "BIP 85 child keys",
            "bip85 child keys",
            "Bip_85 child keys",
        ] {
            for typed in ["bip85", "BIP-85", "bip 85", "Bip 85", "85", "child bip85"] {
                assert!(finds(text, typed), "{typed:?} in {text:?}");
            }
        }
        assert!(!finds("BIP-85", "bip39"));
        assert!(!finds("BIP-85 child keys", "bip85 wallet"));
        // Marks alone are no word to find; words kept apart stay apart.
        assert!(finds("BIP-85", "-"));
        assert!(!finds("ab cd", "bc"));
        assert!(finds("Zażółć", "ZAŻÓŁĆ"));
    }
}
