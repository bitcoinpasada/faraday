//! Check my copy: the numbers a drawn SeedQR holds, the grid it is copied onto and the typed
//! check of words, a passphrase on paper and a value.

use faraday_app_test::TestView;
use faraday_kernel::AtLock;
use faraday_port::event::Key;
use faraday_text::Text;

use crate::copy_check::{
    Typed, WordCheck, copy_indices, copy_key, electrum_copy_matches, pin_on, seedqr_side,
};
use faraday_bip::keys::Network;
use faraday_keys::Keys;

fn typed(c: &mut WordCheck, text: &str, v: &TestView) {
    for ch in text.chars() {
        let _ = c.key(Key::Char(ch), &v.ctx());
    }
}

/// Invariant: A Standard SeedQR of 48 or 96 digits and a Compact one of 16 or 32 bytes give the words' numbers, a copy of another length or with a number past the list gives none, and a copy whose last word is wrong still reads.
/// Regression: A SeedQR copied by hand with one word wrong is refused as unreadable, so the person is not told which word differs.
/// Owner: app
#[test]
fn a_drawn_seedqr_gives_its_words_numbers() {
    let standard = "000000000000000000000000000000000000000000000003";
    let n = copy_indices(standard.as_bytes()).unwrap();
    assert_eq!(&n.as_slice()[..11], &[0; 11]);
    assert_eq!(n.as_slice()[11], 3);
    // The checksum is not asked: the last word is another and the copy still reads.
    let wrong = "000000000000000000000000000000000000000000000004";
    assert_eq!(copy_indices(wrong.as_bytes()).unwrap().as_slice()[11], 4);
    let compact = copy_indices(&[0u8; 16]).unwrap();
    assert_eq!(compact.as_slice().len(), 12);
    assert_eq!(compact.as_slice()[11], 3);
    assert!(copy_indices(&[0u8; 32]).unwrap().as_slice().len() == 24);
    assert!(copy_indices(b"0000").is_none());
    assert!(copy_indices(b"").is_none());
    let past = "000000000000000000000000000000000000000000002048";
    assert!(copy_indices(past.as_bytes()).is_none());
    assert!(copy_indices(&[0u8; 17]).is_none());
}

/// Invariant: A SeedQR of 12 words is drawn 25 squares a side standard and 21 compact, one of 24 words 29 and 25, and the copy grid's mark stays on the grid whatever it was.
/// Regression: The copy grid is drawn at the wrong size for the seed, or its mark is left past the last block after a smaller grid.
/// Owner: app
#[test]
fn the_copy_grid_is_the_seedqrs_size_and_keeps_its_mark_on_it() {
    assert_eq!(seedqr_side(12, false), 25);
    assert_eq!(seedqr_side(12, true), 21);
    assert_eq!(seedqr_side(24, false), 29);
    assert_eq!(seedqr_side(24, true), 25);
    // Blocks of five: 21 is five a side, 29 six a side.
    assert_eq!(pin_on(false, 35, 21), 24);
    assert_eq!(pin_on(false, 35, 29), 35);
    assert_eq!(pin_on(true, 40, 25), 24);
    assert_eq!(pin_on(false, 3, 25), 3);
    assert!(copy_key(true, false, Key::Left));
    assert!(!copy_key(true, true, Key::Left));
    assert!(copy_key(true, true, Key::Down));
    assert!(!copy_key(false, false, Key::Down));
}

/// Invariant: A value typed back takes printable ASCII, says so on anything else, compares on Enter, closes on Escape and is gone after a lock.
/// Regression: A copy of a backup's value takes a character the backup cannot hold, or stays typed after a lock.
/// Owner: app
#[test]
fn a_value_typed_back_is_printable_ascii_and_gone_at_lock() {
    let v = TestView::device();
    let mut c = WordCheck::value();
    typed(&mut c, "ab c~", &v);
    assert_eq!(c.whole().as_str(), "ab c~");
    assert_eq!(c.key(Key::Char('\u{e9}'), &v.ctx()), Typed::Nothing);
    assert!(c.error().is_some());
    assert_eq!(c.whole().as_str(), "ab c~");
    let _ = c.key(Key::Backspace, &v.ctx());
    assert!(c.error().is_none());
    assert_eq!(c.whole().as_str(), "ab c");
    assert_eq!(c.key(Key::Enter, &v.ctx()), Typed::Compare);
    assert_eq!(c.key(Key::Escape, &v.ctx()), Typed::Close);
    assert!(c.holds().typed);
    c.at_lock();
    assert!(!c.holds().typed);
    assert!(c.whole().is_empty());
}

/// Invariant: A passphrase on paper typed back is held in the passphrase field, compares on Enter and is gone after a lock.
/// Regression: A passphrase typed back is left in a plain text after the check is locked.
/// Owner: app
#[test]
fn a_passphrase_typed_back_compares_on_enter_and_is_gone_at_lock() {
    let v = TestView::device();
    let mut c = WordCheck::passphrase();
    typed(&mut c, "hunter", &v);
    assert_eq!(c.whole().as_str(), "hunter");
    assert_eq!(c.key(Key::Enter, &v.ctx()), Typed::Compare);
    c.at_lock();
    assert!(!c.holds().typed);
    assert!(c.whole().is_empty());
}

/// Invariant: The words typed back are taken as each is finished, and a word that differs keeps the words before it, names the line, and typing goes on from it.
/// Regression: A wrong word clears the whole check, so a person retypes words that were right.
/// Owner: app
#[test]
fn a_word_that_differs_keeps_the_words_before_it() {
    let v = TestView::device();
    let mut c = WordCheck::words(12, false);
    typed(&mut c, "abandon abandon zoo abandon ", &v);
    assert_eq!(c.taken(), 4);
    c.wrong(3, Text::of("line"), &v.ctx());
    assert_eq!(c.taken(), 2);
    assert_eq!(c.error().map(Text::as_str), Some("line"));
    typed(&mut c, "abandon ", &v);
    assert_eq!(c.taken(), 3);
    assert!(c.holds().typed);
    c.at_lock();
    assert!(!c.holds().typed);
}

const ELECTRUM_WORDS: &str =
    "bitter grass shiver impose acquire brush forget axis eager alone wine silver";

fn electrum_key(v: &TestView, extension: &str) -> Keys {
    let mut keys = Keys::on(Network::Mainnet);
    keys.add_electrum(v.ctx().compute, ELECTRUM_WORDS, extension, "")
        .unwrap();
    keys
}

fn compared(keys: &Keys, v: &TestView, words: &str, extension: Option<&str>) -> Option<bool> {
    let mut w = WordCheck::electrum_words(false);
    typed(&mut w, words, v);
    let e = extension.map(|t| {
        let mut e = WordCheck::electrum_extension();
        typed(&mut e, t, v);
        e
    });
    electrum_copy_matches(keys, 0, &mut w, e.as_ref())
}

/// Invariant: An Electrum key's words and extension typed back compare through the key's own comparison: the same words and an extension that Electrum's normalisation makes the same match, a word or the extension that differs does not, and a missing extension where the key has one does not.
/// Regression: The read-back of Electrum's words compares by its own rule, so a copy with the wrong extension, or with a word changed, is said to match; or a correct extension in capitals is said to differ.
/// Owner: app
#[test]
fn an_electrum_copy_typed_back_is_compared_as_the_key_compares_it() {
    let v = TestView::device();
    let keys = electrum_key(&v, "Électrum Pass");
    let words = format!("{ELECTRUM_WORDS} ");
    assert_eq!(
        compared(&keys, &v, &words, Some("ELECTRUM  pass")),
        Some(true)
    );
    assert_eq!(
        compared(&keys, &v, &words, Some("electrum pas")),
        Some(false)
    );
    assert_eq!(compared(&keys, &v, &words, None), Some(false));
    let changed = format!("{} ", ELECTRUM_WORDS.replace("silver", "gold"));
    assert_eq!(
        compared(&keys, &v, &changed, Some("electrum pass")),
        Some(false)
    );
    // A word that is not on the list is a copy that differs, not an error.
    let off = format!("{} ", ELECTRUM_WORDS.replace("silver", "zzzz"));
    assert_eq!(
        compared(&keys, &v, &off, Some("electrum pass")),
        Some(false)
    );
}

/// Invariant: A standard Electrum seed, of twelve words or of thirteen, typed back matches its key, and the same seed with one word changed does not.
/// Regression: The read-back compares only segwit seeds of twelve words, so a standard seed or a thirteen-word one is said to differ from its own words, or a changed word is said to match.
/// Owner: app
#[test]
fn a_standard_electrum_copy_of_twelve_or_thirteen_words_is_compared_as_its_key() {
    let v = TestView::device();
    // Electrum's own vectors: `test_electrum_seed_standard` and a thirteen-word standard seed.
    for words in [
        "cycle rocket west magnet parrot shuffle foot correct salt library feed song",
        "cram swing cover prefer miss modify ritual silly deliver chunk behind inform able",
    ] {
        let mut keys = Keys::on(Network::Mainnet);
        keys.add_electrum(v.ctx().compute, words, "", "").unwrap();
        assert_eq!(compared(&keys, &v, &format!("{words} "), None), Some(true));
        let last = words.rsplit(' ').next().unwrap();
        let other = if last == "song" { "able" } else { "song" };
        let changed = format!("{} {other} ", &words[..words.len() - last.len() - 1]);
        assert_eq!(compared(&keys, &v, &changed, None), Some(false));
    }
}

/// Invariant: Where an Electrum key has no extension the check reads none: a copy with words alone matches, and an extension typed anyway is not read.
/// Regression: A key with no extension is said to differ from its own words because an extension field was typed in, or a BIP-39 key is compared as an Electrum one.
/// Owner: app
#[test]
fn a_key_without_an_extension_is_checked_by_its_words_alone() {
    let v = TestView::device();
    let keys = electrum_key(&v, "");
    let words = format!("{ELECTRUM_WORDS} ");
    assert_eq!(compared(&keys, &v, &words, None), Some(true));
    assert_eq!(compared(&keys, &v, &words, Some("stray")), Some(true));
    let mut bip39 = Keys::on(Network::Mainnet);
    bip39
        .add_words(
            v.ctx().compute,
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
            "",
            None,
        )
        .unwrap();
    assert_eq!(compared(&bip39, &v, &words, None), None);
}

/// Invariant: Electrum's words are typed on the English list's grid at 12 or 13 words and its extension in the pass field's Electrum kind, and both are gone after a lock.
/// Regression: The extension is typed into BIP-39's field (ASCII only, 100 at most), or the typed words survive a lock.
/// Owner: app
#[test]
fn an_electrum_copy_is_wiped_at_lock_and_its_extension_takes_what_bip39_refuses() {
    let v = TestView::device();
    let mut w = WordCheck::electrum_words(false);
    typed(&mut w, "bitter grass ", &v);
    let mut e = WordCheck::electrum_extension();
    typed(&mut e, "é-ñ 日本", &v);
    assert_eq!(e.whole().as_str(), "é-ñ 日本");
    assert_eq!(w.taken(), 2);
    w.at_lock();
    e.at_lock();
    assert!(!w.holds().typed);
    assert!(e.whole().is_empty());
}
