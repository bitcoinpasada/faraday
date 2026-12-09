//! New key's dice show their working on the device as a person rolls: the count with the last
//! roll, the word being made (each roll's face over its bits, a 5 or 6 rolled again), Words so
//! far a row a word (its rolls over their bits, its number and the word, the last word's dropped
//! bit and checksum), Typed or Buttons, Undo and Clear, dice flips and coins one bit an entry, and
//! a word pressed opens the BIP-39 list there. The words made are the published dice vectors'.

use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_port::event::{Input, TouchPhase};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::{KeysPress, Run, open_keys_page, understood};
use crate::{AppPress, Press};

/// The wide display and the Pi's panel.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (480, 640, 286)];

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
fn new_key_way(size: (u16, u16, u16), way: Way) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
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
fn drawn(run: &mut Run, is: impl Fn(&Press) -> bool) -> bool {
    run.wheel_until(&is, -40);
    run.wheel_until(&is, 40);
    run.draws_where(is)
}

/// Every text line the page draws, the wheel taking it from its top to its foot.
fn all_texts(run: &mut Run) -> Vec<String> {
    run.wheel_until(&|_| false, -40);
    let mut seen = Vec::new();
    for _ in 0..60 {
        seen.extend(run.texts());
        for x in [240, 900] {
            run.input(Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 8,
            });
        }
        run.rest();
    }
    seen.extend(run.texts());
    // A sheet scrolls by less than the page: its foot too.
    run.wheel_until(&|_| false, 40);
    run.rest();
    seen.extend(run.texts());
    seen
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

/// Words so far's eye pressed (on their page on the Pi's panel) and the device check answered:
/// the working shows.
fn show_working(run: &mut Run) {
    open_words_page(run);
    let eye = making(M::Show);
    assert!(
        drawn(run, |p| *p == eye),
        "{:?}: Words so far's eye: {:?}",
        run.size,
        run.texts()
    );
    run.touch(&eye);
    run.rest();
    // The device check asks once a session, before the first secret shows.
    let asked = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Devices(
                faraday_devices::Press::Understood
            )))
        )
    };
    if run.draws_where(asked) {
        understood(run);
        run.rest();
    }
}

/// The pointer moved over the control whose press is `press` and its button pressed there.
fn click(run: &mut Run, press: &Press) {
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

/// Invariant: On a wide display the dice start Typed (the box, no face keys) and on the Pi's panel on Buttons (the six faces); a press on the other choice switches, and a face pressed or typed is a roll either way.
/// Regression: The dice step offers only six buttons, with no box to type the rolls into and no way between the two.
/// Owner: app
#[test]
fn dice_start_typed_on_a_wide_display_and_on_buttons_on_the_pi() {
    for (size, typed) in [(SIZES[0], true), (SIZES[1], false)] {
        let mut run = new_key_way(size, Way::DiceWords);
        let face = making(M::Roll(3));
        assert_eq!(
            drawn(&mut run, |p| *p == face),
            !typed,
            "{size:?}: the face keys stand on Buttons alone"
        );
        assert_eq!(
            shows(&mut run, EN.keygen_dice_faces_caption),
            typed,
            "{size:?}: the box stands on Typed alone"
        );
        run.touch(&making(M::Typing(!typed)));
        run.rest();
        assert_eq!(drawn(&mut run, |p| *p == face), typed, "{size:?}: switched");
        if typed {
            run.touch(&face);
        } else {
            run.typed("3");
        }
        run.rest();
        assert!(shows(&mut run, "1 of 70 rolls"), "{size:?}: a roll is in");
    }
}

/// Invariant: Typed rolls show the word being made and Words so far: each roll's face over its two bits, the sixth's one bit, the eleven bits as the word's number and the word; all 1s name abandon (= 0, word 1 of the list), all 4s zoo (= 2047), at a wide display and on the Pi's panel.
/// Regression: The step shows only "Entries 8 of 70" and masked words, with nothing of how the rolls became them.
/// Owner: app
#[test]
fn typed_rolls_show_each_words_working() {
    for size in SIZES {
        for (rolls, word, number) in [("111111", "abandon", 0), ("444444", "zoo", 2047)] {
            let mut run = new_key_way(size, Way::DiceWords);
            run.typed(rolls);
            run.rest();
            assert!(
                shows(&mut run, EN.keygen_word_being_made),
                "{size:?}: the strip"
            );
            assert!(!shows(&mut run, word), "{size:?}: masked before the eye");
            assert!(shows(&mut run, "6 of 70 rolls"), "{size:?}: the count");
            show_working(&mut run);
            let texts = all_texts(&mut run);
            let has = |t: &str| texts.iter().any(|x| x == t);
            assert!(has(word), "{size:?}: the word: {texts:?}");
            assert!(
                has(&format!(
                    "= {number} \u{b7} word {} of the list",
                    number + 1
                )),
                "{size:?}: its number and place in the list: {texts:?}"
            );
            close_words_page(&mut run);
            assert!(
                shows(&mut run, &format!("= {number}")),
                "{size:?}: the strip's number"
            );
            let bits = if rolls.starts_with('1') { "00" } else { "11" };
            let coin = if rolls.starts_with('1') { "0" } else { "1" };
            assert!(
                has(bits) && has(coin),
                "{size:?}: a roll over its bits: {texts:?}"
            );
        }
    }
}

/// Invariant: A 5 or 6 among a word's first five rolls is shown struck with "Rolled again" and is not counted; the next roll is the word's.
/// Regression: A 5 or 6 typed vanishes with nothing said, or is counted as a roll of the word.
/// Owner: app
#[test]
fn a_five_or_six_is_rolled_again_and_not_counted() {
    for size in SIZES {
        let mut run = new_key_way(size, Way::DiceWords);
        run.typed("25");
        run.rest();
        assert!(
            shows(&mut run, EN.keygen_rolled_again),
            "{size:?}: Rolled again"
        );
        assert!(shows(&mut run, "1 of 70 rolls"), "{size:?}: not counted");
        run.typed("3");
        run.rest();
        assert!(!shows(&mut run, EN.keygen_rolled_again), "{size:?}: gone");
        assert!(shows(&mut run, "2 of 70 rolls"));
    }
}

/// Invariant: All 1s make abandon eleven times and about, the published dice vector; the last word's row shows its kept bits, the dropped bit and, once the words are made, the checksum and the word about (= 3); Undo takes a roll back and Clear every roll.
/// Regression: The last word's checksum is not shown, or what is shown is not what is made; Undo or Clear leaves the working of the rolls taken back.
/// Owner: app
#[test]
fn the_last_word_shows_its_checksum_and_undo_and_clear_take_rolls_back() {
    for size in SIZES {
        let mut run = new_key_way(size, Way::DiceWords);
        run.typed(&"1".repeat(70));
        run.rest();
        show_working(&mut run);
        // The line wraps on the Pi's page: its first line is enough.
        let to_come = &EN.keygen_the_checksum[..20];
        let texts = all_texts(&mut run);
        assert!(
            texts.iter().any(|t| t.starts_with(to_come)),
            "{size:?}: the checksum still to come: {texts:?}"
        );
        close_words_page(&mut run);
        let next = new_key(FlowPress::continue_hit());
        run.touch(&next);
        run.rest();
        run.touch(&new_key(FlowPress::Back));
        run.rest();
        show_working(&mut run);
        let texts = all_texts(&mut run);
        let has = |t: &str| texts.iter().any(|x| x == t);
        assert!(has("about"), "{size:?}: the words made's last: {texts:?}");
        assert!(has("= 3 \u{b7} word 4 of the list"), "{size:?}: {texts:?}");
        assert!(has(EN.keygen_checksum), "{size:?}: the checksum's label");
        close_words_page(&mut run);
        run.touch(&making(M::Undo));
        run.rest();
        assert!(shows(&mut run, "69 of 70 rolls"), "{size:?}: Undo");
        assert!(!shows(&mut run, "about"), "{size:?}: no word made");
        run.touch(&making(M::Clear));
        run.rest();
        assert!(shows(&mut run, "0 of 70 rolls"), "{size:?}: Clear");
        assert!(!shows(&mut run, "abandon"), "{size:?}: no working left");
    }
}

/// Invariant: Dice flips and coins show the same working one bit an entry: eleven dice read as flips (1 to 3 is 0) or eleven tails name abandon, the faces or H and T over their bits.
/// Regression: Dice flips and coins show no working, or a two-bit roll's.
/// Owner: app
#[test]
fn dice_flips_and_coins_show_one_bit_an_entry() {
    for size in SIZES {
        for (way, entries, face) in [(Way::DiceFlips, "1", "1"), (Way::Coins, "T", "T")] {
            let mut run = new_key_way(size, way);
            run.typed(&entries.repeat(11));
            run.rest();
            assert!(
                shows(&mut run, "11 of 128 flips"),
                "{size:?} {way:?}: the count"
            );
            show_working(&mut run);
            let texts = all_texts(&mut run);
            let has = |t: &str| texts.iter().any(|x| x == t);
            assert!(has("abandon"), "{size:?} {way:?}: {texts:?}");
            assert!(has("= 0 \u{b7} word 1 of the list"), "{size:?} {way:?}");
            assert!(has(face) && has("0"), "{size:?} {way:?}: face over bit");
            assert!(!has("00"), "{size:?} {way:?}: one bit an entry");
        }
    }
}

/// Invariant: A word of Words so far, pressed by the pointer or by a touch (the Pi's press), opens the 2048-word BIP-39 list with that word marked; Close puts the list away and the word stays in Words so far.
/// Regression: A word in Words so far takes no press, so a person cannot check it in the list.
/// Owner: app
#[test]
fn a_word_pressed_opens_the_word_list_there() {
    for size in SIZES {
        for pointer in [true, false] {
            let mut run = new_key_way(size, Way::DiceWords);
            run.typed("444444");
            run.rest();
            show_working(&mut run);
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
}

/// Invariant: On the Pi's panel Words so far stand behind a "Words so far · n" button, n the words made, with no rows in the card; the button opens them as a page whose eye shows each word's working, and Back closes it. A wide display holds them under the pad, with no button.
/// Regression: The Pi's card stacks every word's rows under the pad, or offers no way to Words so far at all.
/// Owner: app
#[test]
fn on_the_pi_words_so_far_stand_behind_their_button() {
    for (size, pi) in [(SIZES[0], false), (SIZES[1], true)] {
        let mut run = new_key_way(size, Way::DiceWords);
        run.typed("444444");
        run.rest();
        let page = making(M::WordsPage(true));
        assert_eq!(drawn(&mut run, |p| *p == page), pi, "{size:?}: the button");
        assert_eq!(
            shows(&mut run, &format!("{} \u{b7} 1", EN.keygen_words_so_far)),
            pi,
            "{size:?}: it counts the words made"
        );
        assert_eq!(
            shows(&mut run, EN.keygen_words_so_far),
            !pi,
            "{size:?}: Words so far in the card"
        );
        if !pi {
            continue;
        }
        show_working(&mut run);
        assert!(shows(&mut run, "= 2047 \u{b7} word 2048 of the list"));
        run.input(Input::Back);
        run.rest();
        assert!(
            !shows(&mut run, "= 2047 \u{b7} word 2048 of the list"),
            "Back closes the page"
        );
        assert!(drawn(&mut run, |p| *p == page), "the button again");
    }
}

/// Invariant: The info button after "Word being made" and the bar's ? on the dice step both open the Guide scrolled to "How dice make your words", in view as it opens, at a wide display and on the Pi's panel.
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
    for size in SIZES {
        for info in [false, true] {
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

/// Invariant: The count shows the entry just made for every way: a card by its rank and suit, a hex digit as typed.
/// Regression: Cards and hex show no "Last:" beside their count.
/// Owner: app
#[test]
fn cards_and_hex_show_their_last_entry() {
    for size in SIZES {
        let mut run = new_key_way(size, Way::Cards);
        run.touch(&making(M::Rank(0)));
        run.rest();
        run.touch(&making(M::Suit(1)));
        run.rest();
        assert!(shows(&mut run, "Last: A\u{2665}"), "{size:?}: the card");
        let mut run = new_key_way(size, Way::Hex);
        run.typed("c");
        run.rest();
        assert!(shows(&mut run, "Last: c"), "{size:?}: the digit");
    }
}
