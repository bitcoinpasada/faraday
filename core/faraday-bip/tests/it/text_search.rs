//! The look-ups for searching a text answer as the constant-time ones do.

use faraday_bip::bip39::{Language, find_english_in_text};
use faraday_bip::slip39;

/// `word` as a tool, a keyboard or a page gives it: each beginning, capitals, a mark on a letter,
/// full-width letters, ligatures, letters that fold to others, something after it.
fn written(word: &str) -> Vec<String> {
    let mut all: Vec<String> = word
        .char_indices()
        .map(|(at, _)| word[..at].to_owned())
        .collect();
    let second = word.char_indices().nth(1).map_or(word.len(), |(at, _)| at);
    let wide = word.chars().map(|c| match c {
        '!'..='~' => char::from_u32(u32::from(c) + 0xFEE0).unwrap_or(c),
        other => other,
    });
    all.extend([
        word.to_owned(),
        word.to_uppercase(),
        word[..second].to_uppercase() + &word[second..],
        format!("{}\u{301}{}", &word[..second], &word[second..]),
        format!("{word}\u{308}\u{308}\u{308}\u{308}\u{308}\u{308}\u{308}\u{308}\u{308}\u{308}"),
        wide.collect(),
        word.replace("ffi", "\u{fb03}")
            .replace("ff", "\u{fb00}")
            .replace("fi", "\u{fb01}")
            .replace("fl", "\u{fb02}")
            .replace("st", "\u{fb06}"),
        word.replace('k', "\u{212a}").replace('s', "\u{17f}"),
        word.replace('i', "\u{130}"),
        format!("{word}s"),
        format!("{word}."),
        format!("{word}\0"),
        format!(" {word}"),
        word.chars().rev().collect(),
    ]);
    all
}

/// Invariant: A word of a text searched for a seed is found on the English list exactly where the constant-time look-up of a seed being read finds it: every word and beginning, in capitals, with accents, in full-width letters and with ligatures.
/// Regression: The quick search read ASCII letters alone, so a seed copied out of a PDF, where fi is one character, was public beside a public key.
/// Owner: domain
#[test]
fn a_text_is_searched_for_english_words_as_a_seed_is_read() {
    let mut found = 0;
    for i in 0..2048u16 {
        let word = Language::English.word(i);
        assert_eq!(find_english_in_text(word), Some(i));
        // The words with a ligature in them, and one in sixteen of the rest: a look-up of the slow
        // kind goes through the whole list.
        if i % 16 != 0 && !["ff", "fi", "fl"].iter().any(|l| word.contains(l)) {
            continue;
        }
        for text in written(word) {
            let plain = Language::English.find_in(&text);
            assert_eq!(find_english_in_text(&text), plain, "{text:?}");
            found += usize::from(plain.is_some() && !text.is_ascii());
        }
    }
    assert!(found > 500, "{found} words outside ASCII were found");
    for lang in Language::ALL {
        for i in (0..2048u16).step_by(97) {
            for text in [lang.word(i), lang.word_display(i)] {
                assert_eq!(find_english_in_text(text), Language::English.find_in(text));
            }
        }
    }
}

/// Invariant: A word of a text searched for a SLIP-39 share is found exactly where the constant-time look-up of a share being read finds it: every word and every beginning of it, and nothing else.
/// Regression: The quick search asked for the whole word, so a share by its words' first four letters was lost.
/// Owner: domain
#[test]
fn a_text_is_searched_for_share_words_as_a_share_is_read() {
    for i in 0..1024u16 {
        for text in written(slip39::word(i)) {
            assert_eq!(
                slip39::index_in_text(&text),
                slip39::index_of(&text),
                "{text:?}"
            );
        }
    }
    for i in 0..2048u16 {
        let text = Language::English.word(i);
        assert_eq!(
            slip39::index_in_text(text),
            slip39::index_of(text),
            "{text:?}"
        );
    }
}
