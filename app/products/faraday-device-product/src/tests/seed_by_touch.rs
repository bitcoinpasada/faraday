//! A seed typed on the Pi's panel, which has no keyboard but the one drawn on it.

use faraday_port::event::{Key, KeyBy};

use super::{Run, go_to};
use crate::{AppPress, Press};

/// Twelve words that others on the list start with (`act`, `action`), so that none is over when its
/// letters are typed, and the fingerprint of their key, worked out outside Faraday (PBKDF2, BIP-32
/// and secp256k1 in Python, which gives `73c5da0a` for the seed of `abandon` and `about`).
const WORDS: &str = "act add age air all arm art bar bus can car top";
const FINGERPRINT: &str = "397c4397";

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
    let mut run = Run::start_at(480, 640, 286);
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

/// Invariant: On the Pi's panel a seed of words that others start with is typed by the drawn keys alone, each word taken by a press on its candidate, which stands in sight over the keyboard, and Add gives that seed's key.
/// Regression: The candidates of an English seed were a line of text and the letters keyboard has no Space, so `act` could only be the last word and such a seed could not be typed.
/// Owner: app
#[test]
fn a_seed_of_words_others_start_with_is_typed_by_touch() {
    let mut run = at_the_grid();
    for word in WORDS.split(' ') {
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
    run.touch_where(add_key(|p| *p == faraday_add_key::Press::Add));
    run.rest();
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
