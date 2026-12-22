//! The dice entry and the rollers, by what a host and a person doing the pad see.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_kernel::session::{self, NoRandomness};
use faraday_kernel::{AnyChange, AtLock, Done, FactsChanged, Feature, Message, Notice, route};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;

use crate::{Msg, Offers, Out, Pad, Press, Randomness, State, dice_word_indices, dice_words};
use faraday_dice::{Act, PerClick, Sim};

fn demo() -> TestView {
    TestView::demo().with_selftest_passed()
}

fn offered() -> State {
    State::new(Offers {
        pointer_keys: false,
        roller: true,
    })
}

fn run(state: &mut State, view: &TestView, msg: Msg) -> Seen<Msg, Out> {
    seen(route::<Randomness>(state, msg, &view.ctx()))
}

fn pad(state: &mut State, view: &TestView, p: Pad) -> Seen<Msg, Out> {
    run(state, view, Msg::from(Press::Dice(p)))
}

fn open(state: &mut State, view: &TestView, tag: usize) {
    let _ = run(state, view, Msg::Press(Press::DiceOpen(tag)));
}

/// The one draw a step asked of the session: 32 bytes, answered with `answer`; the message the
/// answer makes.
fn answered(mut s: Seen<Msg, Out>, answer: Result<Vec<u8>, NoRandomness>) -> Msg {
    assert_eq!(s.changes.len(), 1, "the roller asks for one draw");
    let (any, reply) = changed(s.changes.remove(0));
    match any {
        AnyChange::Session(session::Change::Draw(d)) => assert_eq!(d.n, 32),
        _ => panic!("not a draw"),
    }
    reply(Done::Session(session::Done::Draw(answer.map(Bytes::new)))).0
}

fn rolls(state: &State) -> String {
    state.dice.rolls().to_string()
}

/// Invariant: A die rolled for a person is one of six equally likely faces: a byte of 252 or more is thrown away, never made a face, and the roller asks the session for more when its answer is used up.
/// Regression: Every byte became a face by its remainder, so the first faces were likelier than the last.
/// Owner: app
#[test]
fn a_rolled_face_skips_the_bytes_that_would_favour_one() {
    let view = demo();
    let mut state = offered();
    open(&mut state, &view, 0);
    let _ = pad(&mut state, &view, Pad::Roller(Act::Per(PerClick::Five)));
    let first = pad(&mut state, &view, Pad::Roller(Act::Roll));
    // Nothing lands before the session answers.
    assert_eq!(rolls(&state), "");
    // Taken from the end: 3 makes a 4; the 31 bytes of 255 before it are all refused.
    let mut bytes = vec![255u8; 32];
    bytes[31] = 3;
    let msg = answered(first, Ok(bytes));
    let next = run(&mut state, &view, msg);
    assert_eq!(rolls(&state), "4");
    // The roller is still owed four faces: it asks again.
    let msg = answered(next, Ok((0..32u8).collect()));
    let _ = run(&mut state, &view, msg);
    // Bytes 31, 30, ... 0 make faces by their remainder; 31 and 30 are fine (below 252).
    assert_eq!(rolls(&state).len(), 5);
    assert!(rolls(&state).bytes().all(|b| (b'1'..=b'6').contains(&b)));
}

/// Invariant: The roller is offered only in Practice where the product offers it and keys may load; anywhere else its presses are refused with their reason and nothing is drawn.
/// Regression: The roller was pressed on the stick or in a real mode and drew randomness for passphrase rolls.
/// Owner: app
#[test]
fn the_roller_is_refused_where_it_is_not_offered() {
    let roll = Pad::Roller(Act::Roll);
    // The device is not Practice, whatever the product's offer.
    let view = TestView::device().with_selftest_passed();
    let mut state = offered();
    open(&mut state, &view, 0);
    let s = pad(&mut state, &view, roll);
    assert!(s.changes.is_empty());
    assert_eq!(s.refused.len(), 1);
    // Practice, but the product does not offer it.
    let view = demo();
    let mut state = State::new(Offers::default());
    open(&mut state, &view, 0);
    let s = pad(&mut state, &view, roll);
    assert!(s.changes.is_empty());
    assert_eq!(s.refused.len(), 1);
    // Practice with the offer, but the self-test not passed: keys may not load.
    let view = TestView::demo();
    let mut state = offered();
    open(&mut state, &view, 0);
    let s = pad(&mut state, &view, roll);
    assert!(s.changes.is_empty());
    assert_eq!(s.refused.len(), 1);
    // Offered: it draws.
    let view = demo();
    let mut state = offered();
    open(&mut state, &view, 0);
    assert_eq!(pad(&mut state, &view, roll).changes.len(), 1);
}

/// Invariant: A draw the session cannot answer (no seed in a minute) ends the roll where it is, enters nothing and asks again for nothing.
/// Regression: A refused draw left the roller waiting for ever and asking the session again at every tick.
/// Owner: app
#[test]
fn a_draw_with_no_answer_ends_the_roll() {
    let view = demo();
    let mut state = offered();
    open(&mut state, &view, 0);
    let s = pad(&mut state, &view, Pad::Roller(Act::Roll));
    let msg = answered(s, Err(NoRandomness::System));
    let after = run(&mut state, &view, msg);
    assert!(after.changes.is_empty());
    assert!(!state.dice.roller().rolling());
    assert_eq!(rolls(&state), "");
}

/// Invariant: Rolled to the end, the dice stop with the word that brings the passphrase to 77 bits, the rolls typed before counted in.
/// Regression: The room left forgets the rolls typed or rounds the words down, so the passphrase ends short of the strength it says or with rolls that make no word.
/// Owner: app
#[test]
fn rolling_to_the_end_stops_at_the_strong_passphrase() {
    let mut state = offered();
    open(&mut state, &demo(), 0);
    for _ in 0..3 {
        let _ = pad(&mut state, &demo(), Pad::Face(2));
    }
    let _ = pad(&mut state, &demo(), Pad::Roller(Act::Per(PerClick::ToEnd)));
    let mut s = pad(&mut state, &demo(), Pad::Roller(Act::Roll));
    for now in 1..100u64 {
        if !s.changes.is_empty() {
            let msg = answered(s, Ok(vec![0; 32]));
            s = run(&mut state, &demo(), msg);
        } else if state.dice.roller().active() {
            let later = demo().with_now(now * 60_000);
            let tick = Notice::Facts(FactsChanged::Time);
            s = seen(<Randomness as Feature>::notice(
                &mut state,
                &tick,
                &later.ctx(),
            ));
        }
    }
    assert!(!state.dice.roller().active(), "it stops by itself");
    // Six words of five dice: the first count of words past 77 bits.
    assert_eq!(rolls(&state), format!("222{}", "1".repeat(27)));
}

/// Invariant: Rolls this computer made and the person took back are not counted as its own: ten typed in their place are all typed.
/// Regression: Backspace leaves the roller's marks, so a passphrase of the person's own dice is called simulated.
/// Owner: app
#[test]
fn rolls_taken_back_are_no_longer_this_computers() {
    let view = demo();
    let mut state = offered();
    open(&mut state, &view, 0);
    let _ = pad(&mut state, &view, Pad::Roller(Act::Per(PerClick::Five)));
    let s = pad(&mut state, &view, Pad::Roller(Act::Roll));
    let msg = answered(s, Ok(vec![0u8; 32]));
    let _ = run(&mut state, &view, msg);
    assert_eq!(rolls(&state), "11111");
    // By the pad's Backspace and by the keyboard's.
    for _ in 0..3 {
        let _ = pad(&mut state, &view, Pad::Face(0));
    }
    for _ in 0..2 {
        let _ = run(&mut state, &view, Msg::Key(Key::Backspace));
    }
    for _ in 0..5 {
        let _ = pad(&mut state, &view, Pad::Face(6));
    }
    let s = pad(&mut state, &view, Pad::Use);
    assert!(matches!(
        s.outs.as_slice(),
        [Out::Used { sim: Sim::No, .. }]
    ));
}

/// Invariant: Digits typed for the number of rolls are no rolls; Enter there gives the keys back to the rolls.
/// Regression: The keys go to the rolls whatever is focused, so a number typed for the roller becomes rolls of the passphrase.
/// Owner: app
#[test]
fn digits_typed_for_the_number_of_rolls_are_no_rolls() {
    let view = demo();
    let mut state = offered();
    open(&mut state, &view, 0);
    let _ = pad(&mut state, &view, Pad::Roller(Act::Count));
    let _ = run(&mut state, &view, Msg::Key(Key::Char('2')));
    assert_eq!(rolls(&state), "");
    assert_eq!(state.dice.roller().typed(), "2");
    let _ = run(&mut state, &view, Msg::Key(Key::Enter));
    let _ = run(&mut state, &view, Msg::Key(Key::Char('5')));
    assert_eq!(rolls(&state), "5");
}

/// Invariant: Use gives the host the words the rolls spell with nothing between them, their bits and which rolls this computer made, and puts the entry away with its rolls wiped; rolls short of a word make an empty phrase.
/// Regression: The words were joined with a space, so the same rolls make another passphrase than before, or Use called all rolls typed when some were rolled.
/// Owner: app
#[test]
fn use_hands_over_the_words_and_the_entry_is_gone() {
    let view = demo();
    let mut state = offered();
    open(&mut state, &view, 7);
    // Five rolled by the roller (byte 0 makes a 1), five typed.
    let _ = pad(&mut state, &view, Pad::Roller(Act::Per(PerClick::Five)));
    let s = pad(&mut state, &view, Pad::Roller(Act::Roll));
    let msg = answered(s, Ok(vec![0u8; 32]));
    let _ = run(&mut state, &view, msg);
    assert_eq!(rolls(&state), "11111");
    for _ in 0..5 {
        let _ = pad(&mut state, &view, Pad::Face(6));
    }
    let s = pad(&mut state, &view, Pad::Use);
    match s.outs.as_slice() {
        [
            Out::Used {
                tag,
                phrase,
                bits,
                sim,
            },
        ] => {
            assert_eq!(*tag, 7);
            assert_eq!(phrase.as_str(), "abacuszoom");
            assert!(
                (*bits - 2.0 * faraday_bip::diceware::List::Large.bits_per_word()).abs() < 0.01
            );
            assert_eq!(*sim, Sim::Some);
        }
        _ => panic!("Use gave the host no words"),
    }
    assert!(!state.dice.is_open());
    assert_eq!(rolls(&state), "");
    // Rolls short of a word make no word: the host is given an empty phrase.
    open(&mut state, &view, 1);
    let _ = pad(&mut state, &view, Pad::Face(3));
    match pad(&mut state, &view, Pad::Use).outs.as_slice() {
        [Out::Used { phrase, bits, .. }] => assert!(phrase.as_str().is_empty() && *bits == 0.0),
        _ => panic!("Use gave the host nothing"),
    }
    assert!(!state.dice.is_open());
}

/// Invariant: The rolls are read in the list's order, five dice for the EFF long list, first die highest: 11111 is its first word and 66666 its last.
/// Regression: Dice were read last die first, so a passphrase from the same rolls differed from the list's.
/// Owner: app
#[test]
fn rolls_are_read_in_the_lists_order() {
    let list = faraday_bip::diceware::List::Large;
    assert_eq!(
        dice_word_indices("11111 66666 12345", list),
        vec![0, 7775, 310]
    );
    assert_eq!(dice_words("11111", list), vec!["abacus"]);
    assert_eq!(dice_words("66666", list), vec!["zoom"]);
}

/// Invariant: A lock wipes the dice rolls and the roller's answer, and the entry is closed; nothing is handed to a host. The answer is gone when a roller opened after the lock has to ask the session for bytes again.
/// Regression: A lock left the rolls of a passphrase being made, or the unused bytes of the roller's answer, in the feature.
/// Owner: app
#[test]
fn a_lock_wipes_the_dice_rolls() {
    let view = demo();
    let mut state = offered();
    open(&mut state, &view, 0);
    let _ = pad(&mut state, &view, Pad::Face(4));
    let _ = run(&mut state, &view, Msg::Key(Key::Char('5')));
    assert_eq!(rolls(&state), "45");
    // The roller is given an answer and uses one byte of it: the rest is held.
    let s = pad(&mut state, &view, Pad::Roller(Act::Roll));
    let msg = answered(s, Ok(vec![0u8; 32]));
    let _ = run(&mut state, &view, msg);
    assert!(state.holds().typed);
    // With bytes still held, another roll asks for none.
    let held = pad(&mut state, &view, Pad::Roller(Act::Roll));
    assert!(held.changes.is_empty());
    state.at_lock();
    assert!(!state.holds().typed);
    assert_eq!(rolls(&state), "");
    assert!(!state.dice.is_open());
    // After the lock the old answer is not used: the roller asks for a new one.
    open(&mut state, &view, 0);
    let s = pad(&mut state, &view, Pad::Roller(Act::Roll));
    let _ = answered(s, Ok(vec![0u8; 32]));
}

/// Invariant: An answer to a draw that arrives after the entry was closed is dropped: keys still reach the page and nothing is held.
/// Regression: The late answer was kept by the roller of a closed entry, so the entry read as open and took the page's keys, and the bytes stayed held.
/// Owner: app
#[test]
fn a_late_answer_after_close_is_dropped() {
    let view = demo();
    let mut state = offered();
    open(&mut state, &view, 0);
    let s = pad(&mut state, &view, Pad::Roller(Act::Roll));
    let msg = answered(s, Ok(vec![0u8; 32]));
    let _ = pad(&mut state, &view, Pad::Close);
    let _ = run(&mut state, &view, msg);
    assert!(!state.dice.is_open());
    assert!(!state.holds().typed);
}

/// Invariant: A die's face, a coin, a card and a pad face reach the feature only as withheld messages, never the public `Msg::Press`, and a roll sent by the public variant is not taken.
/// Regression: `From<Press>` sent every press to `Msg::Press`, so the person's rolls were public messages (spec rule V6).
/// Owner: app
#[test]
fn rolls_reach_the_feature_only_through_a_withheld_message() {
    let view = demo();
    let mut state = offered();
    open(&mut state, &view, 0);
    for p in [
        Press::Roll(3),
        Press::Flip(true),
        Press::Rank(2),
        Press::Suit(1),
        Press::Dice(Pad::Face(4)),
    ] {
        assert!(Msg::from(p).public().is_none());
    }
    assert!(Msg::from(Press::Back).public().is_some());
    let _ = run(&mut state, &view, Msg::Press(Press::Dice(Pad::Face(4))));
    assert_eq!(rolls(&state), "");
    let _ = pad(&mut state, &view, Pad::Face(4));
    assert_eq!(rolls(&state), "4");
}
