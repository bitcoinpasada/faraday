//! The copy-check part: the numbers a drawn SeedQR holds, a scanned copy against the key it is said
//! to be of, and the typed check of words and of a passphrase on paper.

use faraday_app_test::{TestView, test_seeds};
use faraday_bip::keys::Network;
use faraday_kernel::AtLock;
use faraday_keys::Keys;
use faraday_port::event::Key;
use faraday_text::Text;

use crate::{Scanned, WordCheck, copy_indices, electrum_extension_matches, scanned};

fn typed(c: &mut WordCheck, text: &str, v: &TestView) {
    for ch in text.chars() {
        let _ = c.key(Key::Char(ch), &v.ctx());
    }
}

/// The digits of a Standard SeedQR of `count` words, all the list's first but the last.
fn digits(count: usize, last: &str) -> String {
    format!("{}{last}", "0000".repeat(count - 1))
}

/// Invariant: A Standard SeedQR of 12 or 24 words and a Compact one give the words' numbers, a copy of another length or with a number past the list gives none, and a copy whose last word is wrong still reads.
/// Regression: A SeedQR copied by hand with one word wrong is refused as unreadable, so the person is not told which word differs (main 450d7f150).
/// Owner: app
#[test]
fn a_drawn_seedqr_gives_its_words_numbers() {
    let numbers = |code: &[u8]| copy_indices(code).map(|n| n.as_slice().to_vec());
    let first = |count: usize, last: u16| {
        let mut out = vec![0; count - 1];
        out.push(last);
        Some(out)
    };
    // The checksum is not asked: the last word is another and the copy still reads.
    for (count, last) in [(12, 3), (12, 4), (24, 102), (24, 2047)] {
        let code = digits(count, &format!("{last:04}"));
        assert_eq!(numbers(code.as_bytes()), first(count, last));
    }
    // Sixteen zero bytes are the seed whose last word is the fourth.
    assert_eq!(numbers(&[0; 16]), first(12, 3));
    assert_eq!(numbers(digits(12, "2048").as_bytes()), None);
    assert_eq!(numbers(digits(11, "0003").as_bytes()), None);
}

/// Invariant: A scanned SeedQR is set against the key it was asked for and no other: that key's own code matches, one with a word wrong names the word, and another loaded key's is told as another seed.
/// Regression: The code is compared with the first key, or with any key that is loaded, so a copy of another seed is said to match.
/// Owner: app
#[test]
fn a_scanned_copy_matches_only_the_key_it_was_asked_for() {
    let seed = |name, words| {
        let mut seed = test_seeds()[0];
        (seed.name, seed.words) = (name, words);
        seed
    };
    let v = TestView::device()
        .with_key(seed(
            "One",
            "legal winner thank year wave sausage worth useful legal winner thank yellow",
        ))
        .with_key(seed(
            "Two",
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        ));
    let own = digits(12, "0003");
    assert_eq!(scanned(own.as_bytes(), 1, &v.ctx()), Scanned::Matches);
    assert_eq!(scanned(&[0; 16], 1, &v.ctx()), Scanned::Matches);
    assert_eq!(scanned(own.as_bytes(), 0, &v.ctx()), Scanned::AnotherSeed);
    let wrong = digits(12, "0004");
    assert_eq!(
        scanned(wrong.as_bytes(), 1, &v.ctx()),
        Scanned::WrongWord(12)
    );
}

/// Invariant: What is typed into a check of a copy, words or a passphrase, is gone after a lock.
/// Regression: One of the two is left out of the lock, so a seed's words or its passphrase stay typed behind it.
/// Owner: app
#[test]
fn what_is_typed_back_is_gone_after_a_lock() {
    let v = TestView::device();
    for (mut check, text) in [
        (WordCheck::words(12, false), "abandon zoo "),
        (WordCheck::passphrase(), "hunter"),
    ] {
        typed(&mut check, text, &v);
        assert!(check.holds().typed);
        check.at_lock();
        assert!(!check.holds().typed);
        assert_eq!(check.taken(), 0);
        assert!(check.whole().is_empty());
    }
}

/// Invariant: A word that differs takes itself and the words after it off the copy typed back, keeps the words before it, and typing goes on from it.
/// Regression: A wrong word clears the whole check, or is kept itself, so a person retypes words that were right or cannot mend the one that was not.
/// Owner: app
#[test]
fn a_word_that_differs_keeps_the_words_before_it() {
    let v = TestView::device();
    let mut c = WordCheck::words(12, false);
    typed(&mut c, "abandon ability zoo able ", &v);
    c.wrong(3, Text::of("line"), &v.ctx());
    typed(&mut c, "about ", &v);
    let kept = c.grid_mut().and_then(|g| g.take_indices().ok());
    assert_eq!(kept.expect("the words").as_slice(), [0, 1, 3]);
}

/// Invariant: An Electrum key's extension typed back matches where Electrum's normalisation makes it the same, accents and capitals included, and no other does: not a shorter one, none for a key that has one, nor any for a key that has none.
/// Regression: The extension is typed into BIP-39's field, which drops an accented letter, or a key with no extension is said to match any typed.
/// Owner: app
#[test]
fn an_electrum_extension_typed_back_matches_only_the_keys_own() {
    let v = TestView::device();
    let words = "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
    let matches = |own: &str, text: &str| {
        let mut keys = Keys::on(Network::Mainnet, true);
        keys.add_electrum(v.ctx().compute, words, own, "").unwrap();
        let mut e = WordCheck::electrum_extension();
        typed(&mut e, text, &v);
        electrum_extension_matches(&keys, 0, &e)
    };
    assert_eq!(matches("Électrum Pass", "ÉLECTRUM  pass"), Some(true));
    assert_eq!(matches("Électrum Pass", "électrum pas"), Some(false));
    assert_eq!(matches("Électrum Pass", ""), Some(false));
    assert_eq!(matches("", ""), Some(true));
    assert_eq!(matches("", "stray"), Some(false));
}
