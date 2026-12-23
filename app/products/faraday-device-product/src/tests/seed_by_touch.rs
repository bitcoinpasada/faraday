//! A seed typed on the Pi's panel, which has no keyboard but the one drawn on it.

use faraday_port::event::{Key, KeyBy};

use faraday_fixture_adapters::Scripted;

use super::{Run, go_to, restore_slot};
use crate::{AppPress, Press};

/// Twelve words that others on the list start with (`act`, `action`), so that none is over when its
/// letters are typed, and the fingerprint of their key, worked out outside Faraday (PBKDF2, BIP-32
/// and secp256k1 in Python, which gives `73c5da0a` for the seed of `abandon` and `about`).
const WORDS: &str = "act add age air all arm art bar bus can car top";
const FINGERPRINT: &str = "397c4397";

/// A passphrase and the fingerprint of the key of [`WORDS`] with it, worked out in the same way
/// (which gives the published `b4e3f5ed` for `abandon` and `about` with `TREZOR`).
const PASSPHRASE: &str = "abc";
const WITH_PASSPHRASE: &str = "05e17cca";

/// A press of Add a key.
fn add_key(is: impl Fn(&faraday_add_key::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::AddKey(a)
            ))) if is(a)
        )
    }
}

/// The key `c` of the keyboard drawn on the panel, typing on Add a key's word grid.
fn drawn_key(c: char) -> impl Fn(&Press) -> bool {
    add_key(move |p| {
        matches!(p, faraday_add_key::Press::Words(t)
            if t.by == KeyBy::Screen && t.key == Key::Char(c))
    })
}

/// Add a key opened from Tools on the Pi's panel.
fn on_add_key() -> Run {
    on_add_key_at((480, 640, 286))
}

/// The same on a window of `size`.
fn on_add_key_at(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    run
}

/// The same, its word grid pressed: the keyboard is up.
fn at_the_grid() -> Run {
    let mut run = on_add_key();
    run.bring_where(add_key(|p| *p == faraday_add_key::Press::Field));
    run.rest();
    run
}

/// `words` typed on the drawn keys, each taken by a press on its pill.
fn take(run: &mut Run, words: &str) {
    for word in words.split(' ') {
        for c in word.chars() {
            run.touch_where(drawn_key(c));
            run.rest();
        }
        // The word typed whole is the first of its candidates, in sight over the keyboard.
        let word_pill = add_key(|p| *p == faraday_add_key::Press::Candidate(0));
        assert!(run.draws_where(&word_pill), "no pill in sight for {word}");
        run.touch_where(&word_pill);
        run.rest();
    }
}

/// Add pressed.
fn add(run: &mut Run) {
    run.touch_where(add_key(|p| *p == faraday_add_key::Press::Add));
    run.rest();
}

/// A press on the line of the page that starts with `text`, brought in sight: `dx` pixels from its
/// left edge.
fn press_on(run: &mut Run, text: &str, dx: impl Fn(i32) -> i32) {
    let drawn = |run: &Run| run.texts().into_iter().find(|t| t.starts_with(text));
    for dy in [40; 30].into_iter().chain([-40; 60]) {
        if drawn(run).is_some() {
            break;
        }
        run.wheel(dy);
        run.rest();
    }
    let line = drawn(run).unwrap_or_else(|| panic!("{text} is not drawn: {:?}", run.texts()));
    let (x, y, w, h) =
        faraday_app_test::ink_text_rect(run.runtime.seen().ink, &line).expect("the line is drawn");
    let at = faraday_port::values::Point {
        x: x + dx(w),
        y: y + h / 2,
    };
    run.fixtures.input(&[Scripted::Touch(at)]);
    run.settle();
    run.rest();
}

/// A press just right of the word `text` in its box: the caret at its end.
fn press_right_of(run: &mut Run, text: &str, dx: i32) {
    press_on(run, text, |w| w + dx);
}

/// The drawn Backspace pressed `times`.
fn backspace(run: &mut Run, times: usize) {
    for _ in 0..times {
        run.touch_where(add_key(|p| {
            matches!(p, faraday_add_key::Press::Words(t)
                if t.by == KeyBy::Screen && t.key == Key::Backspace)
        }));
        run.rest();
    }
}

/// `word`, which no other starts with, typed on the drawn keys: it takes itself.
fn spell(run: &mut Run, word: &str) {
    for c in word.chars() {
        run.touch_where(drawn_key(c));
        run.rest();
    }
}

/// Whether Add gave the key of [`WORDS`].
fn gave_the_key(run: &Run) -> bool {
    run.texts().iter().any(|t| t.contains(FINGERPRINT))
}

/// The passphrase typed in both boxes by the drawn keys, each box pressed first.
fn type_the_passphrase(run: &mut Run) {
    use faraday_pass_field::{Press as Pass, Which};
    for which in [Which::First, Which::Again] {
        run.bring_where(add_key(
            |p| matches!(p, faraday_add_key::Press::Pass(Pass::Box(w)) if *w == which),
        ));
        run.rest();
        for c in PASSPHRASE.chars() {
            run.touch_where(add_key(|p| {
                matches!(p, faraday_add_key::Press::PassKey(t)
                    if t.by == KeyBy::Screen && t.key == Key::Char(c))
            }));
            run.rest();
        }
    }
}

/// Invariant: On the Pi's panel a seed of words that others start with is typed by the drawn keys alone, each word taken by a press on its candidate, which stands in sight over the keyboard, and Add gives that seed's key.
/// Regression: The candidates of an English seed were a line of text and the letters keyboard has no Space, so `act` could only be the last word and such a seed could not be typed.
/// Owner: app
#[test]
fn a_seed_of_words_others_start_with_is_typed_by_touch() {
    let mut run = at_the_grid();
    take(&mut run, WORDS);
    add(&mut run);
    assert!(
        run.texts().iter().any(|t| t.contains(FINGERPRINT)),
        "the key of the words typed: {:?}",
        run.texts()
    );
}

/// Invariant: On the Pi's panel a press on a cell, where the page was scrolled down past the word being typed, brings that word and its candidates back in sight over the keyboard.
/// Regression: The page stayed at the cells, so the person typed on with neither the word nor the pills that take it on the screen.
/// Owner: app
#[test]
fn a_cell_pressed_brings_its_word_and_candidates_in_sight() {
    let mut run = at_the_grid();
    for c in ['a', 'c'] {
        run.touch_where(drawn_key(c));
        run.rest();
    }
    let pill = add_key(|p| *p == faraday_add_key::Press::Candidate(0));
    assert!(run.draws_where(&pill), "in sight while typed");
    run.wheel_until(&add_key(|p| *p == faraday_add_key::Press::Add), 40);
    run.rest();
    assert!(!run.draws_where(&pill), "the page is scrolled past them");
    run.touch_drawn(&add_key(|p| *p == faraday_add_key::Press::Field));
    run.rest();
    assert!(run.draws_where(&pill), "back in sight: {:?}", run.texts());
}

/// Invariant: On the Pi's panel a word typed fast, with the page still on its way to it, ends in sight over the keyboard with its candidates.
/// Regression: Each change of the candidates sent the page on by the whole way again, so it slid past the word and the person typed blind.
/// Owner: app
#[test]
fn a_word_typed_fast_ends_in_sight() {
    let mut run = on_add_key();
    run.typed("act");
    run.rest();
    run.rest();
    let pill = add_key(|p| *p == faraday_add_key::Press::Candidate(0));
    assert!(run.draws_where(&pill), "in sight: {:?}", run.texts());
    assert!(run.texts().iter().any(|t| t == "Word 1"));
}

/// Invariant: On the Pi's panel a word in the middle erased to nothing keeps its box, the caret and the keyboard, and another word typed and picked takes its place, the words after it as they were: Add gives that seed's key.
/// Regression: The emptied word lost its box, so the caret went, the keyboard went down, and a seed with one wrong word could only be cleared and typed again.
/// Owner: app
#[test]
fn a_wrong_word_in_the_middle_is_replaced_by_touch() {
    let mut run = at_the_grid();
    // `zoo` in place of the second word, `add`: no other word starts with it, so it takes itself.
    take(&mut run, "act");
    spell(&mut run, "zoo");
    take(&mut run, WORDS.strip_prefix("act add ").unwrap_or_default());
    press_right_of(&mut run, "zoo", 2);
    backspace(&mut run, 4);
    assert!(
        run.texts().iter().any(|t| t == "Word 2"),
        "{:?}",
        run.texts()
    );
    take(&mut run, "add");
    add(&mut run);
    assert!(
        run.texts().iter().any(|t| t.contains(FINGERPRINT)),
        "the key of the words as corrected: {:?}",
        run.texts()
    );
}

/// Invariant: On the Pi's panel a press on an empty box types on at the end of the words, and changes none taken.
/// Regression: The press went to the nearest word, so the next letters were added to a word already taken.
/// Owner: app
#[test]
fn an_empty_box_pressed_types_on_at_the_end() {
    let mut run = at_the_grid();
    let (first, rest) = WORDS.split_at("act add age air".len());
    take(&mut run, first);
    // The box at the left of the next row, nearer to the fourth word than to the fifth box.
    press_right_of(&mut run, "7", 20);
    assert!(
        run.texts().iter().any(|t| t == "Word 5"),
        "{:?}",
        run.texts()
    );
    take(&mut run, rest.trim());
    add(&mut run);
    assert!(
        run.texts().iter().any(|t| t.contains(FINGERPRINT)),
        "the key of the words typed: {:?}",
        run.texts()
    );
}

/// Invariant: On the Pi's panel a seed's passphrase is typed in both boxes by the drawn keys, the keyboard up as each is pressed, and Add gives the key of the words with it.
/// Regression: The passphrase's boxes had no route for their keys, so no keyboard came up and a seed with a passphrase could not be entered.
/// Owner: app
#[test]
fn a_seeds_passphrase_is_typed_by_touch() {
    let mut run = at_the_grid();
    take(&mut run, WORDS);
    type_the_passphrase(&mut run);
    add(&mut run);
    assert!(
        run.texts().iter().any(|t| t.contains(WITH_PASSPHRASE)),
        "the key with the passphrase: {:?}",
        run.texts()
    );
}

/// Invariant: On the Pi's panel a seed with a passphrase is entered by the drawn keys alone into Restore's open slot, which shows that key.
/// Regression: Add a key opened for a slot raised no keyboard for the passphrase, so a wallet whose seed has one could not be restored on the device.
/// Owner: app
#[test]
fn a_seed_with_a_passphrase_fills_a_restore_slot_by_touch() {
    let mut run = restore_slot::at_the_slot((480, 640, 286));
    let words = restore_slot::words_way();
    run.scroll_to(&words);
    run.touch(&words);
    run.rest();
    run.bring_where(add_key(|p| *p == faraday_add_key::Press::Field));
    run.rest();
    take(&mut run, WORDS);
    type_the_passphrase(&mut run);
    add(&mut run);
    let lines = run.page_lines();
    assert!(
        lines.iter().any(|t| t.contains(WITH_PASSPHRASE)),
        "the slot holds the key: {lines:?}"
    );
}

/// Invariant: On the Pi's panel a word pressed in its middle and erased from there keeps its box, however often Backspace is pressed, and the words after it keep theirs: what is left of it is erased from its end, another word picked, and Add gives the seed's key.
/// Regression: At the word's first letter Backspace glued what was left to the word before, which no drawn key parts again.
/// Owner: app
#[test]
fn a_word_erased_from_its_middle_stays_apart_from_the_one_before() {
    let mut run = at_the_grid();
    take(&mut run, "act");
    spell(&mut run, "abandon");
    take(&mut run, WORDS.strip_prefix("act add ").unwrap_or_default());
    press_on(&mut run, "aba", |w| w / 2);
    backspace(&mut run, 9);
    assert!(
        run.texts().iter().any(|t| t == "Word 2"),
        "{:?}",
        run.texts()
    );
    let left = run
        .texts()
        .into_iter()
        .find(|t| t.len() > 1 && "abandon".ends_with(t.as_str()));
    let left = left.expect("the letters after the caret stay");
    press_right_of(&mut run, &left, 2);
    backspace(&mut run, 9);
    take(&mut run, "add");
    add(&mut run);
    assert!(gave_the_key(&run), "{:?}", run.texts());
}

/// Invariant: Twelve words with the fifth box emptied and its word typed after the last are refused by Add, which says that box 5 is empty; the word at the end erased and typed in its box, by touch alone, they are taken.
/// Regression: The empty box was passed over, so the words were taken in another order than the boxes', and one time in sixteen another key was added with nothing said.
/// Owner: app
#[test]
fn an_empty_box_among_the_words_is_refused_and_put_right_by_touch() {
    let mut run = at_the_grid();
    take(&mut run, WORDS);
    press_right_of(&mut run, "all", 2);
    backspace(&mut run, 3);
    // Another word looked at and taken again: the caret goes to the end, after the twelfth.
    press_right_of(&mut run, "bar", 2);
    run.touch_where(add_key(|p| *p == faraday_add_key::Press::Candidate(0)));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "Word 13"),
        "{:?}",
        run.texts()
    );
    take(&mut run, "all");
    add(&mut run);
    let refusal = faraday_strings::fill(faraday_strings::EN.forms_word_box_empty, &["5"]);
    assert!(!gave_the_key(&run));
    let lines = run.page_lines();
    assert!(lines.contains(&refusal), "{lines:?}");
    press_right_of(&mut run, "5", 20);
    take(&mut run, "all");
    // The word at the end: the Space after it and its letters.
    backspace(&mut run, 4);
    add(&mut run);
    assert!(gave_the_key(&run), "{:?}", run.texts());
}

/// Invariant: On the Pi's panel a word placed too many is removed by touch: erased in its box, and the empty box closed by Backspace at the first letter of the next word.
/// Regression: Backspace there did nothing, so a word too many could only be taken out by erasing every word after it.
/// Owner: app
#[test]
fn a_word_too_many_is_removed_by_touch() {
    let mut run = at_the_grid();
    take(&mut run, "act");
    spell(&mut run, "zoo");
    take(&mut run, WORDS.strip_prefix("act ").unwrap_or_default());
    press_right_of(&mut run, "zoo", 2);
    backspace(&mut run, 3);
    // The number of the next box: the caret goes to its word's first letter.
    press_on(&mut run, "3", |w| w / 2);
    backspace(&mut run, 1);
    add(&mut run);
    assert!(gave_the_key(&run), "{:?}", run.texts());
}

/// `text` typed on a real keyboard.
fn keyboard(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(faraday_port::event::Input::Key(Key::Char(c)));
    }
    run.rest();
}

/// Invariant: With a real keyboard a word corrected in the middle is ended with Space as any word is, and Add takes the words.
/// Regression: That Space left an empty box after the word, so an ordinary correction ended in a refusal.
/// Owner: app
#[test]
fn a_middle_word_corrected_with_a_keyboard_ends_with_space() {
    let mut run = on_add_key_at((1280, 800, 96));
    keyboard(&mut run, &WORDS.replacen("add", "zoo", 1));
    press_right_of(&mut run, "zoo", 2);
    for _ in 0..3 {
        run.input(faraday_port::event::Input::Key(Key::Backspace));
    }
    keyboard(&mut run, "add ");
    add(&mut run);
    assert!(gave_the_key(&run), "{:?}", run.texts());
}

/// Invariant: With a real keyboard a word left out is put in after another by two Spaces at that one's end, the second making its box.
/// Regression: No key made a box between two words, so every word after the one left out had to be typed again.
/// Owner: app
#[test]
fn a_word_left_out_is_put_in_with_a_second_space() {
    let mut run = on_add_key_at((1280, 800, 96));
    keyboard(&mut run, &WORDS.replacen("add ", "", 1));
    press_right_of(&mut run, "act", 2);
    keyboard(&mut run, "  add");
    add(&mut run);
    assert!(gave_the_key(&run), "{:?}", run.texts());
}
