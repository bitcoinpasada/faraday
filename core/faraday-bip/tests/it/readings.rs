//! The Mandarin readings the two Chinese keyboards look words up by, and
//! the composed forms the Japanese and Korean lists are read in.

use faraday_bip::bip39::Language;
use faraday_bip::wordlists::readings::SYLLABLES;

fn only_char(word: &str) -> char {
    let mut chars = word.chars();
    let c = chars.next().expect("a word is not empty");
    assert_eq!(chars.next(), None, "{word} is more than one character");
    c
}

/// Invariant: Every word of both Chinese lists has a reading the keyboards can type: a known syllable and a tone from 1 to 5.
/// Regression: A regenerated or reordered readings table leaves a character with no reading the lookup finds, so a word of a seed cannot be typed.
/// Owner: domain
#[test]
fn every_chinese_character_can_be_read_aloud() {
    for lang in [Language::ChineseSimplified, Language::ChineseTraditional] {
        for i in 0..2048u16 {
            let c = only_char(lang.word(i));
            let readings = lang.readings(c);
            assert!(!readings.is_empty(), "{c} has no reading");
            for &(syllable, tone) in readings {
                assert!(usize::from(syllable) < SYLLABLES.len(), "{c}");
                assert!((1..=5).contains(&tone), "{c} has tone {tone}");
            }
        }
    }
}

/// Invariant: Every syllable is spelt in lower-case ASCII pinyin and in bopomofo, the keys the two Chinese keyboards have.
/// Regression: A regenerated table keeps a tone mark or another letter in a spelling, so its characters cannot be typed.
/// Owner: domain
#[test]
fn a_reading_is_spelled_in_both_alphabets() {
    for s in SYLLABLES {
        assert!(!s.pinyin.is_empty());
        assert!(s.pinyin.bytes().all(|b| b.is_ascii_lowercase()));
        assert!(!s.zhuyin.is_empty(), "{} has no 注音", s.pinyin);
        assert!(
            s.zhuyin
                .chars()
                .all(|c| ('\u{3105}'..='\u{3129}').contains(&c)),
            "{} is spelled {} , which is not bopomofo",
            s.pinyin,
            s.zhuyin
        );
    }
}

/// Invariant: Typing a spelling with no tone offers every character read with a syllable it starts, and a tone narrows the offer to that tone.
/// Regression: The prefix match becomes a whole-syllable or substring match, or the tone is not applied, so the strip offers the wrong characters.
/// Owner: domain
#[test]
fn typing_a_reading_finds_the_character_it_names() {
    let lang = Language::ChineseSimplified;
    let found = |prefix: &str, tone| -> Vec<char> {
        lang.candidates_pinyin(prefix, tone)
            .map(|i| only_char(lang.word(i)))
            .collect()
    };

    // `yi` is 一; its tone narrows the strip and keeps 一, which is first tone.
    assert!(found("yi", None).contains(&'一'), "yi did not find 一");
    assert!(found("yi", Some(1)).contains(&'一'));
    assert!(!found("yi", Some(3)).contains(&'一'));
    // A prefix, not a whole syllable: `zh` reaches every zh- syllable.
    assert!(found("zh", None).contains(&'中'));
    assert!(!found("zho", None).contains(&'张'));
    assert_eq!(found("", None).len(), 2048);
}

/// Invariant: Every word of a list published decomposed (Japanese, Korean, Spanish, French) is shown composed: no combining mark or conjoining jamo is left.
/// Regression: The generated display list keeps a decomposed word, so a word a person writes down is shown in pieces.
/// Owner: domain
/// The Japanese list is published as base kana plus combining voicing
/// marks, the Korean list as conjoining jamo and the Spanish and French
/// lists with combining accents; a reader sees them composed.
#[test]
fn every_list_published_decomposed_is_read_composed() {
    for i in 0..2048u16 {
        for lang in [Language::Spanish, Language::French] {
            assert!(
                lang.word_display(i)
                    .chars()
                    .all(|c| !('\u{300}'..='\u{36f}').contains(&c)),
                "{} #{i}",
                lang.name()
            );
        }
        assert!(
            Language::Japanese
                .word_display(i)
                .chars()
                .all(|c| !matches!(c, '\u{3099}' | '\u{309a}'))
        );
        assert!(
            Language::Korean
                .word_display(i)
                .chars()
                .all(|c| ('\u{ac00}'..='\u{d7a3}').contains(&c))
        );
    }
}

/// Invariant: A list whose published words are already composed is shown exactly as published.
/// Regression: The generator normalises or folds a display list, so a word a person writes down is not the published word.
/// Owner: domain
/// A list whose published words are already composed reads exactly as it
/// is published.
#[test]
fn the_other_lists_are_read_as_published() {
    for lang in Language::ALL {
        if matches!(
            lang,
            Language::Japanese | Language::Korean | Language::Spanish | Language::French
        ) {
            continue;
        }
        for i in 0..2048u16 {
            assert_eq!(lang.word_display(i), lang.word(i), "{} #{i}", lang.name());
        }
    }
}

/// Invariant: Every character of both Chinese lists is offered under each of its readings, with its tone, on its own list's keyboard.
/// Regression: The toned match or a spelling's table is changed, so a character of a seed is not offered under a reading it has.
/// Owner: domain
/// Every character of both lists can be typed: each of its readings,
/// with its tone, offers it. Mandarin is heavily homophonic, so the
/// candidate strip is how one of a homophone group is taken.
#[test]
fn every_character_is_reachable_by_each_of_its_readings() {
    for lang in [Language::ChineseSimplified, Language::ChineseTraditional] {
        for i in 0..2048u16 {
            let c = only_char(lang.word(i));
            for (spelling, tone) in lang.word_readings(i) {
                let found: Vec<u16> = if lang == Language::ChineseSimplified {
                    lang.candidates_pinyin(spelling, Some(tone)).collect()
                } else {
                    lang.candidates_zhuyin(spelling, Some(tone)).collect()
                };
                assert!(
                    found.contains(&i),
                    "{c} is not offered under {spelling} tone {tone}"
                );
            }
        }
    }
}
