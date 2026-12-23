//! New key's dice show their working on the device as a person rolls: the count with the last
//! roll, the word being made (each roll's face over its bits, a 5 or 6 rolled again), Words so
//! far a row a word (its rolls over their bits, its number and the word, the last word's dropped
//! bit and checksum), dice flips and coins one bit an entry, and a word pressed opens the BIP-39
//! list there. The words made are the published dice vectors'.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_port::event::{Input, TouchPhase};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::{KeysPress, Run, open_keys_page};
use crate::{AppPress, Press};

/// The wide display and the Pi's panel.
pub(super) const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (480, 640, 286)];

/// A press on New key's page.
fn new_key(p: FlowPress<faraday_keygen::Step, P>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::KeyGen(p),
    )))
}

/// A press on New key's making.
fn making(m: M) -> Press {
    new_key(FlowPress::Own(P::Making(m)))
}

/// New key opened on a display of `size`, twelve words and `way` pressed: on Entries.
pub(super) fn new_key_way(size: (u16, u16, u16), way: Way) -> Run {
    rolling(Run::start_at(size.0, size.1, size.2), way)
}

/// New key opened from Home on `run`, twelve words made by `way`.
pub(super) fn rolling(mut run: Run, way: Way) -> Run {
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    for press in [
        FlowPress::Own(P::Start(0)),
        FlowPress::Own(P::Making(M::Words(12))),
        FlowPress::Own(P::Making(M::Way(way.index()))),
    ] {
        run.touch(&new_key(press));
        run.rest();
    }
    run.watch_text();
    run
}

/// Whether a control whose press `is` is drawn anywhere on the page, scrolled to from either end.
pub(super) fn drawn(run: &mut Run, is: impl Fn(&Press) -> bool) -> bool {
    run.wheel_until(&is, -40);
    run.wheel_until(&is, 40);
    run.draws_where(is)
}

/// Every text line the page draws, the wheel taking it from its top to its foot.
fn all_texts(run: &mut Run) -> Vec<String> {
    run.page_lines()
}

/// Whether a line exactly `text` is drawn anywhere on the page.
fn shows(run: &mut Run, text: &str) -> bool {
    all_texts(run).iter().any(|t| t == text)
}

/// On the Pi's panel Words so far stand behind their button: pressed, their page opens.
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

/// The pointer moved over the control whose press is `press` and its button pressed there.
pub(super) fn click(run: &mut Run, press: &Press) {
    run.scroll_to(press);
    let top = run.runtime.hits().iter().map(|h| h.layer).max();
    let rect = run
        .runtime
        .hits()
        .iter()
        .find(|h| Some(h.layer) == top && h.press == *press)
        .map(|h| h.rect)
        .expect("the control is on the screen");
    let at = faraday_port::values::Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    run.input(Input::Hover(Some(at)));
    run.input(Input::Touch {
        at,
        phase: TouchPhase::Down,
    });
    run.input(Input::Touch {
        at,
        phase: TouchPhase::Up,
    });
    run.rest();
}

/// Invariant: Typed rolls show the word being made and Words so far with no eye to press: each roll's face over its two bits, the sixth's one bit, the eleven bits as the word's number, its place in the list and the word; all 4s are zoo (= 2047).
/// Regression: The step shows only "Entries 8 of 70" and masked words, with nothing of how the rolls became them, or the working hides behind an eye though the rolls are on the screen.
/// Owner: app
#[test]
fn typed_rolls_show_each_words_working() {
    let mut run = new_key_way(SIZES[0], Way::DiceWords);
    run.typed("444444");
    run.rest();
    assert!(!drawn(&mut run, |p| *p == making(M::Show)), "no eye");
    let texts = all_texts(&mut run);
    for line in [
        EN.keygen_word_being_made,
        "6 of 70 rolls",
        "zoo",
        "= 2047 \u{b7} word 2048 of the list",
        "= 2047",
        "11",
        "1",
    ] {
        assert!(texts.iter().any(|t| t == line), "{line}: {texts:?}");
    }
}

/// Invariant: A 5 or 6 among a word's first five rolls is shown struck with "Rolled again" and is not counted; the next roll is the word's.
/// Regression: A 5 or 6 typed vanishes with nothing said, or is counted as a roll of the word.
/// Owner: app
#[test]
fn a_five_or_six_is_rolled_again_and_not_counted() {
    let mut run = new_key_way(SIZES[1], Way::DiceWords);
    run.typed("25");
    run.rest();
    assert!(shows(&mut run, EN.keygen_rolled_again), "Rolled again");
    assert!(shows(&mut run, "1 of 70 rolls"), "not counted");
    run.typed("3");
    run.rest();
    assert!(!shows(&mut run, EN.keygen_rolled_again), "gone");
    assert!(shows(&mut run, "2 of 70 rolls"));
}

/// Invariant: All 1s make abandon eleven times and about, the published dice vector; the last word's row shows its kept bits, the dropped bit and, once the words are made, the checksum and the word about (= 3).
/// Regression: The last word's checksum is not shown, or what is shown is not what is made; Words so far number their rows from 2.
/// Owner: app
#[test]
fn the_last_word_shows_its_checksum() {
    let mut run = new_key_way(SIZES[1], Way::DiceWords);
    run.typed(&"1".repeat(70));
    run.rest();
    open_words_page(&mut run);
    // The line wraps on the Pi's page: its first line is enough.
    let to_come = &EN.keygen_the_checksum[..20];
    let texts = all_texts(&mut run);
    assert!(
        texts.iter().any(|t| t.starts_with(to_come)),
        "the checksum still to come: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "12") && !texts.iter().any(|t| t == "13"),
        "twelve rows, numbered 1 to 12: {texts:?}"
    );
    close_words_page(&mut run);
    let next = new_key(FlowPress::continue_hit());
    run.touch(&next);
    run.rest();
    run.touch(&new_key(FlowPress::Back));
    run.rest();
    open_words_page(&mut run);
    let texts = all_texts(&mut run);
    let has = |t: &str| texts.iter().any(|x| x == t);
    assert!(has("about"), "the words made's last: {texts:?}");
    assert!(has("= 3 \u{b7} word 4 of the list"), "{texts:?}");
    assert!(has(EN.keygen_checksum), "the checksum's label");
}

/// Invariant: Dice flips and coins show the same working one bit an entry: eleven dice read as flips (1 to 3 is 0) or eleven tails name abandon, the faces or H and T over their bits.
/// Regression: Dice flips and coins show no working, or a two-bit roll's.
/// Owner: app
#[test]
fn dice_flips_and_coins_show_one_bit_an_entry() {
    for (way, entries, face) in [(Way::DiceFlips, "1", "1"), (Way::Coins, "T", "T")] {
        let mut run = new_key_way(SIZES[1], way);
        run.typed(&entries.repeat(11));
        run.rest();
        assert!(shows(&mut run, "11 of 128 flips"), "{way:?}: the count");
        open_words_page(&mut run);
        let texts = all_texts(&mut run);
        let has = |t: &str| texts.iter().any(|x| x == t);
        assert!(has("abandon"), "{way:?}: {texts:?}");
        assert!(has("= 0 \u{b7} word 1 of the list"), "{way:?}");
        assert!(has(face) && has("0"), "{way:?}: face over bit");
        assert!(!has("00"), "{way:?}: one bit an entry");
    }
}

/// Invariant: A word of Words so far, pressed by the pointer or by a touch (the Pi's press), opens the 2048-word BIP-39 list with that word marked at once, with no eye to press first; Close puts the list away and Words so far stand as they were.
/// Regression: A word in Words so far takes no press, so a person cannot check it in the list; or the list opens only after an eye and closing it takes Words so far with it.
/// Owner: app
#[test]
fn a_word_pressed_opens_the_word_list_there() {
    for (size, pointer) in [(SIZES[0], true), (SIZES[1], false)] {
        let mut run = new_key_way(size, Way::DiceWords);
        run.typed("444444");
        run.rest();
        open_words_page(&mut run);
        let word = making(M::List(Some(2047)));
        assert!(
            drawn(&mut run, |p| *p == word),
            "{size:?}: the word's press"
        );
        assert!(
            !drawn(&mut run, |p| *p == making(M::Show)),
            "{size:?}: no eye to press first"
        );
        if pointer {
            click(&mut run, &word);
        } else {
            run.touch(&word);
        }
        // The sheet rises and the list glides to the word: a second's rest.
        run.rest();
        run.rest();
        // The list is the top layer, brought to zoo: its place, the word and its eleven bits,
        // which only the list draws as one line.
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
        assert!(shows(&mut run, "zoo"), "{size:?}: Words so far as it was");
        assert!(
            shows(&mut run, "= 2047 \u{b7} word 2048 of the list"),
            "{size:?}: Words so far's row, on its page on the Pi's panel"
        );
    }
}

/// Invariant: On the Pi's panel Words so far stand behind a "Words so far · n" button, n the words made, with no rows in the card; the button opens them as a page that shows each word's working, and Back closes it.
/// Regression: The Pi's card stacks every word's rows under the pad, or offers no way to Words so far at all.
/// Owner: app
#[test]
fn on_the_pi_words_so_far_stand_behind_their_button() {
    const ROW: &str = "= 2047 \u{b7} word 2048 of the list";
    let mut run = new_key_way(SIZES[1], Way::DiceWords);
    run.typed("444444");
    run.rest();
    let page = making(M::WordsPage(true));
    assert!(drawn(&mut run, |p| *p == page), "the button");
    assert!(
        shows(&mut run, &format!("{} \u{b7} 1", EN.keygen_words_so_far)),
        "it counts the words made"
    );
    assert!(!shows(&mut run, ROW), "no rows in the card");
    open_words_page(&mut run);
    assert!(shows(&mut run, ROW));
    run.input(Input::Back);
    run.rest();
    assert!(!shows(&mut run, ROW), "Back closes the page");
    assert!(drawn(&mut run, |p| *p == page), "the button again");
}

/// Invariant: The info button after "Word being made" and the bar's ? on the dice step both open the Guide scrolled to "How dice make your words", in view as it opens: the info button at a wide display, the ? on the Pi's panel.
/// Regression: The dice step offers no way to the rules of how rolls make words, or the ? opens New key's page from its top (the view order to the section was never carried out).
/// Owner: app
#[test]
fn the_strips_info_and_the_bars_guide_open_how_dice_make_your_words() {
    const SECTION: &str = "How dice make your words";
    let guide = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Guide(
                faraday_guide_sheet::Press::Open(_)
            )))
        )
    };
    for (size, info) in [(SIZES[0], true), (SIZES[1], false)] {
        let mut run = new_key_way(size, Way::DiceWords);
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
        // The guide is up, on New key's page, opened at the dice's section: it is in view
        // without a turn of the wheel.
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

/// Invariant: The Guide opened again from the dice step comes to "How dice make your words" in the same place as the first time, whether the last opening was read down past it or back up above it.
/// Regression: The view orders to start the guide at its top and at a section were never carried out, so it came back where it was left; or a section above the screen was taken for the screen's top edge.
/// Owner: app
#[test]
fn the_guide_opened_again_comes_back_to_its_dice_section() {
    const SECTION: &str = "How dice make your words";
    let guide = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Guide(
                faraday_guide_sheet::Press::Open(_)
            )))
        )
    };
    let close = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Guide(
                faraday_guide_sheet::Press::Close
            )))
        )
    };
    // The small panel: the guide is a sheet there, with no pane or strip to take the place.
    let mut run = new_key_way(SIZES[1], Way::DiceWords);
    run.typed("3");
    run.rest();
    let section = |run: &Run| faraday_app_test::ink_text_rect(run.runtime.seen().ink, SECTION);
    let settle = |run: &mut Run| {
        for _ in 0..4 {
            run.rest();
        }
    };
    run.touch_where(guide);
    settle(&mut run);
    let first = section(&run).expect("the section is in view");
    for dy in [60_i16, -60] {
        for _ in 0..16 {
            run.input(Input::Wheel {
                at: run.over_the_page(240, 320),
                dx: 0,
                dy,
            });
        }
        settle(&mut run);
        assert_ne!(section(&run), Some(first), "read away from the section");
        run.touch_where(close);
        run.rest();
        run.touch_where(guide);
        settle(&mut run);
        assert_eq!(section(&run), Some(first), "opened again at its section");
    }
}
