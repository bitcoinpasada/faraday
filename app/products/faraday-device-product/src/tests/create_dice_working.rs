//! Make a new wallet's key making shows its working as New key's does: the word being made (each
//! roll's face over its bits, a 5 or 6 rolled again, a word complete and the next begun), a flip
//! or a coin one bit an entry, and the strip's info button and the bar's ? both opening the Guide
//! at "How dice make your words". The words are the published dice vectors'.

use faraday_create::{NewKind, Press as C};
use faraday_key_making::{Press as M, Way};
use faraday_strings::EN;

use super::dice_working::{SIZES, click, drawn};
use super::{Run, create_press};
use crate::{AppPress, Press};
use faraday_port::event::Input;

/// A press on Make a new wallet's key making.
fn making(m: M) -> Press {
    create_press(C::Making(m))
}

/// Make a new wallet opened on a display of `size`, a single key backed up as words, twelve words
/// and `way` chosen under Other ways: the pad is up.
pub(super) fn card_way(size: (u16, u16, u16), way: Way) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
        C::Making(M::Words(12)),
        C::OtherWays,
        C::Making(M::Way(way.index())),
    ] {
        run.rest();
        run.touch(&create_press(press));
    }
    run.rest();
    run.watch_text();
    run
}

/// Every text line the page draws, the wheel taking it from its top to its foot (the Keys card on
/// the Pi's panel lists every way above the pad, so the page is long).
fn all_texts(run: &mut Run) -> Vec<String> {
    run.wheel_until(&|_| false, -40);
    let mut seen = Vec::new();
    for _ in 0..80 {
        seen.extend(run.texts());
        for x in [240, 900] {
            run.input(Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 24,
            });
        }
        run.rest();
    }
    seen.extend(run.texts());
    seen
}

/// Whether a line exactly `text` is drawn anywhere on the page.
fn shows(run: &mut Run, text: &str) -> bool {
    all_texts(run).iter().any(|t| t == text)
}

/// On the Pi's panel Words so far stand behind their button: pressed, their page opens. A wide
/// display holds them under the pad.
fn open_words_page(run: &mut Run) {
    let page = making(M::WordsPage(true));
    if drawn(run, |p| *p == page) {
        run.touch(&page);
        run.rest();
    }
}

/// Words so far's page, where it is open, closed by its Close.
fn close_words_page(run: &mut Run) {
    let close = making(M::WordsPage(false));
    if run.draws_where(|p| *p == close) {
        run.touch(&close);
        run.rest();
    }
}

/// Whether the card draws an eye or a Show anywhere: the working has none.
fn has_eye(run: &mut Run) -> bool {
    drawn(run, |p| *p == making(M::Show))
}

/// Invariant: Rolls typed into Make a new wallet's dice show the word being made with no eye to press: each roll's face over its bits and, once six are in, the number and the word (all 1s name abandon, = 0); Words so far hold the word and its place in the list; a seventh roll begins the next word, at a wide display and on the Pi's panel.
/// Regression: Make a new wallet's dice step shows the count and the pad with no strip of the word being made, or hides the working behind an eye though the rolls are on the screen.
/// Owner: app
#[test]
fn rolls_on_the_wallets_card_show_the_word_being_made() {
    for size in SIZES {
        let mut run = card_way(size, Way::DiceWords);
        run.typed("111111");
        run.rest();
        let strip = all_texts(&mut run);
        let has = |texts: &[String], t: &str| texts.iter().any(|x| x == t);
        assert!(
            has(&strip, EN.keygen_word_being_made),
            "{size:?}: the strip: {strip:?}"
        );
        assert!(has(&strip, "Word 1"), "{size:?}: its place");
        assert!(has(&strip, "6 of 70 rolls"), "{size:?}: the count");
        assert!(
            has(&strip, "abandon"),
            "{size:?}: the word, no eye: {strip:?}"
        );
        assert!(
            has(&strip, "00") && has(&strip, "0"),
            "{size:?}: a roll over its bits: {strip:?}"
        );
        assert!(
            has(&strip, "= 0"),
            "{size:?}: the strip's number: {strip:?}"
        );
        assert!(!has_eye(&mut run), "{size:?}: no eye to press");
        // Words so far: the word and its place in the list.
        open_words_page(&mut run);
        let rows = all_texts(&mut run);
        assert!(
            has(&rows, "= 0 \u{b7} word 1 of the list"),
            "{size:?}: Words so far's row: {rows:?}"
        );
        close_words_page(&mut run);
        // A seventh roll begins the next word: the strip is on Word 2 and its number is gone.
        run.typed("4");
        run.rest();
        let next = all_texts(&mut run);
        assert!(
            has(&next, "Word 2"),
            "{size:?}: the next word begun: {next:?}"
        );
        assert!(
            !has(&next, "= 0"),
            "{size:?}: the finished word's number leaves the strip: {next:?}"
        );
    }
}

/// Invariant: A 5 or 6 among a word's first five rolls typed on Make a new wallet's card is shown struck with "Rolled again" and is not counted; the next roll is the word's.
/// Regression: The card shows a 5 or 6 as nothing, or counts it as a roll of the word.
/// Owner: app
#[test]
fn a_five_or_six_on_the_wallets_card_is_rolled_again() {
    for size in SIZES {
        let mut run = card_way(size, Way::DiceWords);
        run.typed("26");
        run.rest();
        assert!(
            shows(&mut run, EN.keygen_rolled_again),
            "{size:?}: Rolled again"
        );
        assert!(shows(&mut run, "1 of 70 rolls"), "{size:?}: not counted");
        run.typed("3");
        run.rest();
        assert!(!shows(&mut run, EN.keygen_rolled_again), "{size:?}: gone");
        assert!(shows(&mut run, "2 of 70 rolls"), "{size:?}: the next roll");
    }
}

/// Invariant: Dice flips and coins entered on Make a new wallet's card show the strip, with no eye, one bit an entry: eleven dice read as flips (1 to 3 is 0) or eleven tails name abandon, the faces or T over their one bit.
/// Regression: The card's flips and coins show no strip, or a two-bit roll's.
/// Owner: app
#[test]
fn flips_and_coins_on_the_wallets_card_show_one_bit_an_entry() {
    for size in SIZES {
        for (way, entries, face) in [(Way::DiceFlips, "1", "1"), (Way::Coins, "T", "T")] {
            let mut run = card_way(size, way);
            run.typed(&entries.repeat(11));
            run.rest();
            assert!(
                shows(&mut run, EN.keygen_word_being_made),
                "{size:?} {way:?}: the strip"
            );
            assert!(
                shows(&mut run, "11 of 128 flips"),
                "{size:?} {way:?}: the count"
            );
            let texts = all_texts(&mut run);
            let has = |t: &str| texts.iter().any(|x| x == t);
            assert!(has("abandon") && has("= 0"), "{size:?} {way:?}: {texts:?}");
            assert!(!has_eye(&mut run), "{size:?} {way:?}: no eye to press");
            assert!(has(face) && has("0"), "{size:?} {way:?}: face over bit");
            assert!(!has("00"), "{size:?} {way:?}: one bit an entry");
        }
    }
}

/// Invariant: A word of the strip or of Words so far on Make a new wallet's card, pressed with the pointer or by touch, opens the BIP-39 list at that word at once, with no eye to press first; Close puts the list away and Words so far stand as they were.
/// Regression: The list opens only after an eye and a sheet's hide closes Words so far, so nothing shows when a word is pressed on Make a new wallet's card, or closing the list leaves Words so far gone.
/// Owner: app
#[test]
fn a_word_pressed_on_the_wallets_card_opens_the_word_list_with_no_eye() {
    for size in SIZES {
        for pointer in [true, false] {
            let mut run = card_way(size, Way::DiceWords);
            run.typed("444444");
            run.rest();
            open_words_page(&mut run);
            assert!(!has_eye(&mut run), "{size:?}: no eye to press first");
            let word = making(M::List(Some(2047)));
            assert!(
                drawn(&mut run, |p| *p == word),
                "{size:?}: the word's press"
            );
            if pointer {
                click(&mut run, &word);
            } else {
                run.touch(&word);
            }
            // The sheet rises and the list glides to the word: a second's rest.
            run.rest();
            run.rest();
            let close = making(M::List(None));
            assert!(
                run.draws_where(|p| *p == close),
                "{size:?} pointer {pointer}: the list is up"
            );
            let texts = run.texts();
            assert!(
                ["2048", "zoo", "11111111111"]
                    .iter()
                    .all(|w| texts.iter().any(|t| t == w)),
                "{size:?} pointer {pointer}: zoo at its place in the list: {texts:?}"
            );
            run.touch(&close);
            run.rest();
            assert!(
                !run.texts().iter().any(|t| t == "11111111111"),
                "{size:?}: closed"
            );
            assert!(
                shows(&mut run, "= 2047 \u{b7} word 2048 of the list"),
                "{size:?}: Words so far's row is as it was"
            );
            assert!(shows(&mut run, "zoo"), "{size:?}: its word");
        }
    }
}

/// Invariant: The info button after "Word being made" and the bar's ? on Make a new wallet's dice step both open the Guide at "How dice make your words", in view as it opens, at a wide display and on the Pi's panel.
/// Regression: The card's strip has no info button, or the bar's ? opens "Make a new wallet"'s Keys section where the dice's rules are not.
/// Owner: app
#[test]
fn the_wallets_strip_info_and_the_bars_guide_open_how_dice_make_your_words() {
    const SECTION: &str = "How dice make your words";
    let guide = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Guide(
                faraday_guide_sheet::Press::Open(_)
            )))
        )
    };
    for size in SIZES {
        for info in [false, true] {
            let mut run = card_way(size, Way::DiceWords);
            run.typed("3");
            run.rest();
            assert!(!shows(&mut run, SECTION), "{size:?}: not before");
            if info {
                let press = making(M::Guide);
                assert!(
                    drawn(&mut run, |p| *p == press),
                    "{size:?}: the info button"
                );
                click(&mut run, &press);
            } else {
                run.touch_where(guide);
            }
            run.rest();
            // A wide window too narrow for the pane holds the guide as the strip at its foot,
            // which opens it whole.
            let expand = |p: &Press| {
                matches!(
                    p,
                    Press::App(AppPress::Device(faraday_device::Press::Guide(
                        faraday_guide_sheet::Press::Expand
                    )))
                )
            };
            if run.draws_where(expand) {
                run.touch_where(expand);
                run.rest();
            }
            let done = |p: &Press| {
                matches!(
                    p,
                    Press::App(AppPress::Device(faraday_device::Press::Guide(
                        faraday_guide_sheet::Press::Close
                    )))
                )
            };
            assert!(
                run.draws_where(done),
                "{size:?} info {info}: the guide is up"
            );
            let seen = run.texts();
            assert!(
                seen.iter().any(|t| t == SECTION),
                "{size:?} info {info}: the Guide opens at its dice section: {seen:?}"
            );
        }
    }
}
