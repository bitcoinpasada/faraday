//! Properties of the embedded wordlists.

use faraday_bip::bip39::Language;
use faraday_bip::wordlists;

/// Invariant: Every word of every BIP-39 list is found at its own index.
/// Regression: The padded compare drops a word's last partial chunk or compares only part of it, so a word of some length is not found or is found at another index.
/// Owner: domain
///
/// One word of each byte length in each list, and the list's last word:
/// the compare's cases follow a word's length, not its letters.
#[test]
fn every_word_round_trips_through_index_of() {
    for lang in Language::ALL {
        let mut lengths = Vec::new();
        for i in 0..2048u16 {
            let w = lang.word(i);
            if i == 2047 || !lengths.contains(&w.len()) {
                lengths.push(w.len());
                assert_eq!(lang.index_of(w), Some(i), "{} #{i}", lang.name());
            }
        }
    }
}

/// Invariant: A text that is a listed word with something added or taken off is not found, whatever its length.
/// Regression: The compare stops checking the length or the zero tail, so a word followed by NUL bytes or letters, up to the slot's width and past it, is found.
/// Owner: domain
///
/// The first and the longest word of each list: the lengths tried run
/// around the slot whatever the word.
#[test]
fn a_changed_word_is_not_found() {
    for lang in Language::ALL {
        let longest = (0..2048u16)
            .max_by_key(|&i| lang.word_nfkd(i).len())
            .unwrap();
        for i in [0, longest] {
            let w = lang.word_nfkd(i);
            assert_eq!(lang.index_of(&format!("{w}\0")), None);
            assert_eq!(lang.index_of(&format!("{w}a")), None);
            assert_eq!(lang.index_of(&format!("{w}{w}{w}{w}{w}{w}")), None);
            if let Some((cut, _)) = w.char_indices().last() {
                assert_eq!(lang.index_of(&w[..cut]).filter(|&j| j == i), None);
            }
            // Every length around the longest word, with the word's own
            // bytes first and the rest zero or a letter.
            for len in (w.len() + 1).max(33)..=41 {
                let rest = len - w.len();
                assert_eq!(lang.index_of(&format!("{w}{}", "\0".repeat(rest))), None);
                assert_eq!(lang.index_of(&format!("{w}{}", "a".repeat(rest))), None);
            }
        }
    }
}

/// Invariant: Electrum's pre-2.0 list holds the words of the published file it names, each followed by a line end, as its SHA-256 says.
/// Regression: A word of the old list is edited, and a pre-2.0 seed reads as a 2.0 seed or as no Electrum seed, with nothing to show the list changed.
/// Owner: domain
#[test]
fn electrums_old_list_is_the_published_file() {
    let mut rebuilt = String::new();
    for w in wordlists::electrum_old::WORDS {
        rebuilt.push_str(w);
        rebuilt.push('\n');
    }
    assert_eq!(
        crate::common::hex(&faraday_crypto::sha256(rebuilt.as_bytes())),
        wordlists::electrum_old::SHA256
    );
}
