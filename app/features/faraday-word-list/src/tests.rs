use faraday_app_test::{TestView, seen};
use faraday_kernel::{FrameSheet, route};

use crate::{LISTS, Msg, Out, Press, State, WordList};

fn run(state: &mut State, msg: Msg) -> faraday_app_test::Seen<Msg, Out> {
    let view = TestView::device();
    seen(route::<WordList>(state, msg, &view.ctx()))
}

fn open_on(k: u8) -> State {
    let mut state = State::new();
    run(&mut state, Msg::Open(k, None));
    state
}

fn type_in(state: &mut State, text: &str) {
    for c in text.chars() {
        run(state, Msg::Typed(c));
    }
}

/// Invariant: The four lists are the real ones, with the numbers and codes a person checks by hand: BIP-39's 2048 words with 11 bits, the EFF large list's 7776 with five dice, each short list's 1296 with four; the first word of each is number 1 at its lowest code.
/// Regression: A list held another list's count, a code was counted from 0 or in the wrong base, or its dice were written last die first.
/// Owner: app
#[test]
fn the_lists_are_the_real_lists_with_their_numbers_and_codes() {
    let counts: Vec<usize> = LISTS.iter().map(|l| l.words().len()).collect();
    assert_eq!(counts, [2048, 7776, 1296, 1296]);
    assert_eq!(LISTS[0].words()[0], "abandon");
    assert_eq!(LISTS[0].code().of(0), "00000000000");
    assert_eq!(LISTS[0].code().of(2047), "11111111111");
    assert_eq!(LISTS[1].code().of(0), "11111");
    // The first die is the highest: word 7 (index 6) is rolled 1 1 1 2 1.
    assert_eq!(LISTS[1].code().of(6), "11121");
    assert_eq!(LISTS[1].code().of(7775), "66666");
    assert_eq!(LISTS[2].code().of(1295), "6666");
}

/// Invariant: The search finds a word by what its word, its number from 1, its bits or its dice begin with, and lists only what it finds, the first marked; a typed digit string is never taken as part of a word.
/// Regression: Only the word was searched, a number was counted from 0, or the bits and the dice were not matched.
/// Owner: app
#[test]
fn the_search_finds_a_word_by_its_word_its_number_its_bits_or_its_dice() {
    let mut state = open_on(0);
    type_in(&mut state, "aban");
    assert_eq!(state.found(), [0]);
    assert_eq!(state.mark(), Some(0));
    // Number 2048 is the last word, "zoo"; its bits are all ones.
    let mut state = open_on(0);
    type_in(&mut state, "2048");
    assert_eq!(state.found(), [2047]);
    let mut state = open_on(0);
    type_in(&mut state, "11111111111");
    assert_eq!(state.found(), [2047]);
    // Dice on the large list: no number has five digits all sixes, so only the last word is found.
    let mut state = open_on(1);
    type_in(&mut state, "66666");
    assert_eq!(state.found(), [7775]);
}

/// Invariant: Backspace takes the search back one character at a time until every word shows again; a character that is no letter or digit is not taken, and the search is at most 12 characters.
/// Regression: Backspace left the list narrowed with an empty search, or a space or a thirteenth character went into the field.
/// Owner: app
#[test]
fn backspace_takes_the_search_back_until_every_word_shows_again() {
    let mut state = open_on(0);
    type_in(&mut state, "ab c");
    assert_eq!(state.find(), "abc");
    type_in(&mut state, "dddddddddddd");
    assert_eq!(state.find().chars().count(), 12);
    for _ in 0..12 {
        run(&mut state, Msg::Erase);
    }
    assert_eq!(state.find(), "");
    assert_eq!(state.found().len(), 2048);
}

/// Invariant: Opening at a word marks it and asks the view to bring it into view; showing another list drops the mark and the search; Back and Escape put the sheet away and forget what was looked up.
/// Regression: The sheet opened at the top with the word out of sight, kept the mark over another list, or kept the search after it closed.
/// Owner: app
#[test]
fn opening_at_a_word_marks_it_and_closing_forgets_it() {
    let mut state = State::new();
    let out = run(&mut state, Msg::Open(1, Some(100)));
    assert!(matches!(
        out.outs[..],
        [Out::Front(Some(FrameSheet::WordList))]
    ));
    assert_eq!(state.mark(), Some(100));
    assert_eq!(out.orders.len(), 2, "back to the top, then to the mark");
    run(&mut state, Msg::Press(Press::Mark(7)));
    assert_eq!(state.mark(), Some(7));
    type_in(&mut state, "a");
    run(&mut state, Msg::Press(Press::List(2)));
    assert_eq!((state.mark(), state.find()), (None, ""));
    assert_eq!(state.found().len(), 1296);
    let out = run(&mut state, Msg::Cancel);
    assert!(matches!(out.outs[..], [Out::Front(None)]));
    assert!(!state.open());
    assert_eq!(state.find(), "");
}
