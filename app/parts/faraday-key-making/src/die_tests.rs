//! The computer's die beside New key's dice: what lands, whose the entries then are, and where it
//! is offered.

use faraday_app_test::{Seen, TestView, done, seen};
use faraday_kernel::Done as Answer;
use faraday_kernel::session::{Done, NoRandomness};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;

use crate::{Act, Msg, PerClick, Press, Sim, State, Way, press_of_key, update};

/// Faraday Demo in Practice.
fn demo() -> TestView {
    TestView::demo().with_selftest_passed()
}

/// New key's making of 12 words by `way`, with the die.
fn begun(way: Way) -> State {
    let mut s = State::new(false, faraday_pass_field::Where::NewKey).with_die();
    let _ = seen(update(
        &mut s,
        Msg::Press(Press::Way(way.index())),
        &demo().ctx(),
    ));
    s
}

fn on(state: &mut State, view: &TestView, p: Press) -> Seen<Msg, faraday_kernel::Never> {
    seen(update(state, Msg::Press(p), &view.ctx()))
}

/// Presses the die `act` and answers each ask for randomness with the next of `answers`. Returns
/// how many it asked for.
fn die(state: &mut State, act: Act, answers: &[[u8; 32]]) -> usize {
    let view = demo();
    let mut out = on(state, &view, Press::Roller(act));
    let mut asked = 0;
    while let Some(change) = out.changes.pop() {
        let bytes = Bytes::new(answers[asked].to_vec());
        asked += 1;
        let msg = done(change, Answer::Session(Done::Draw(Ok(bytes))));
        out = seen(update(state, msg, &view.ctx()));
    }
    asked
}

/// An answer whose bytes, taken from its end, are `faces` over and over.
fn faces(faces: &[u8]) -> [u8; 32] {
    let mut answer = [0u8; 32];
    for (at, b) in answer.iter_mut().rev().enumerate() {
        *b = faces[at % faces.len()] - 1;
    }
    answer
}

fn typed(state: &mut State, keys: &str) {
    for c in keys.chars() {
        let p = press_of_key(state, Key::Char(c)).expect("an entry");
        let _ = on(state, &demo(), p);
    }
}

/// Invariant: What the computer's die rolls is entered as the same faces typed are, by every way that takes dice: under Dice words a 5 or 6 the word takes no entry from is rolled again, as flips a face is its side.
/// Regression: The die's values went round the procedure, so a 5 or 6 stood on the entries and the words were not those the same dice make on paper.
/// Owner: app
#[test]
fn a_rolled_face_is_entered_as_a_typed_one() {
    for way in [
        Way::DiceWords,
        Way::DiceHashed,
        Way::DiceSixAsZero,
        Way::DiceFlips,
    ] {
        let mut rolled = begun(way);
        let _ = die(&mut rolled, Act::Per(PerClick::Ten), &[]);
        assert_eq!(
            die(&mut rolled, Act::Roll, &[faces(&[1, 5, 6, 3, 4, 2])]),
            1
        );
        let mut by_hand = begun(way);
        typed(&mut by_hand, "1563421563");
        assert_eq!(rolled.entries(), by_hand.entries(), "{:?}", way.index());
        assert!(rolled.any_entered());
        assert_eq!(rolled.simulated(), Sim::All);
        assert_eq!(by_hand.simulated(), Sim::No);
    }
}

/// Invariant: To the end rolls until every entry is in, the rolls the word takes no entry from made up for, and the words are then those of the same dice typed.
/// Regression: To the end stopped at as many rolls as entries were missing, so with 5s and 6s rolled again the entries were short.
/// Owner: app
#[test]
fn to_the_end_fills_the_entries() {
    let mut rolled = begun(Way::DiceWords);
    let _ = die(&mut rolled, Act::Per(PerClick::ToEnd), &[]);
    let answers = [faces(&[6, 1, 5, 2, 3, 4]); 12];
    let asked = die(&mut rolled, Act::Roll, &answers);
    assert!(asked > 2, "an answer is asked for when one is used up");
    let (have, need) = rolled.progress();
    assert_eq!(have, need);
    let mut by_hand = begun(Way::DiceWords);
    let each = "615234".repeat(5) + "61";
    typed(&mut by_hand, &each.repeat(asked));
    for s in [&mut rolled, &mut by_hand] {
        let _ = on(s, &demo(), Press::Finish);
        assert!(s.made());
    }
    assert_eq!(rolled.indices(), by_hand.indices());
}

/// Invariant: The making knows whose dice its entries are: all the computer's, some of them, or none once the rolled ones are taken back or cleared.
/// Regression: A key of rolls taken back and typed again by hand still said its dice were simulated, or one the computer helped with said nothing.
/// Owner: app
#[test]
fn rolled_and_typed_entries_are_told_apart() {
    let mut s = begun(Way::DiceHashed);
    assert_eq!(s.simulated(), Sim::No);
    let _ = die(&mut s, Act::Roll, &[faces(&[3])]);
    assert_eq!(s.simulated(), Sim::All);
    typed(&mut s, "4");
    assert_eq!(s.simulated(), Sim::Some);
    for _ in 0..2 {
        let _ = on(&mut s, &demo(), Press::Undo);
    }
    typed(&mut s, "4");
    assert_eq!(s.simulated(), Sim::No);
    let _ = die(&mut s, Act::Roll, &[]);
    let _ = on(&mut s, &demo(), Press::Clear);
    typed(&mut s, "44");
    assert_eq!(s.simulated(), Sim::No);
}

/// Invariant: The die is New key's on Faraday Demo in Practice alone: on the device, in another mode, in a wallet's Keys card, on another source or with a stick in it is not offered, and a press on it enters nothing and asks for no randomness.
/// Regression: The die was offered by the mode alone, so the device's own Practice rolled a key's dice for the person.
/// Owner: app
#[test]
fn the_die_is_offered_only_on_faraday_demo_in_practice() {
    let refused = |mut s: State, view: &TestView, (practice, online): (bool, bool), what: &str| {
        let mut cx = view.ctx();
        cx.view.mode.practice = practice;
        cx.view.mode.online = online;
        assert!(!s.die_offered(&cx.view), "{what}");
        let out = seen(update(&mut s, Msg::Press(Press::Roller(Act::Roll)), &cx));
        assert!(out.changes.is_empty(), "{what} asks for nothing");
        assert!(!s.any_entered() && !s.die_rolling(), "{what}");
    };
    let dice = || begun(Way::DiceWords);
    let yes = (true, true);
    assert!(dice().die_offered(&demo().ctx().view));
    refused(begun(Way::Coins), &demo(), yes, "coins");
    let card = State::new(true, faraday_pass_field::Where::MakeSlot);
    refused(card, &demo(), yes, "a wallet's card");
    refused(dice(), &demo(), (true, false), "the device's Practice");
    refused(
        dice(),
        &demo(),
        (false, true),
        "a test network on Faraday Demo",
    );
    refused(dice(), &TestView::demo(), yes, "before the self-test");
    let stick = demo().with_sticks(vec![crate::tests::a_stick()]);
    refused(dice(), &stick, yes, "a stick in");
}

/// Invariant: A click with no randomness to be had ends with nothing entered, and the next click asks again.
/// Regression: A click whose randomness never came waited for it for ever, and New key took no Back.
/// Owner: app
#[test]
fn a_click_with_no_randomness_ends() {
    let mut s = begun(Way::DiceWords);
    for _ in 0..2 {
        let mut out = on(&mut s, &demo(), Press::Roller(Act::Roll));
        assert!(s.die_rolling(), "waits");
        let change = out.changes.pop().expect("an ask");
        let msg = done(
            change,
            Answer::Session(Done::Draw(Err(NoRandomness::System))),
        );
        let _ = seen(update(&mut s, msg, &demo().ctx()));
        assert!(!s.die_rolling() && !s.any_entered());
    }
}

/// Invariant: After Number is pressed the digits typed are the number of rolls a click makes, not rolls, until Enter or a press on the pad gives the keys back.
/// Regression: The digits of the number were entered as rolls of the key.
/// Owner: app
#[test]
fn the_number_typed_is_not_a_roll() {
    let mut s = begun(Way::DiceHashed);
    let _ = die(&mut s, Act::Count, &[]);
    typed(&mut s, "4");
    assert!(!s.any_entered());
    let enter = press_of_key(&s, Key::Enter).expect("ends the number");
    let _ = on(&mut s, &demo(), enter);
    typed(&mut s, "2");
    assert_eq!(s.progress().0, 1);
    let _ = die(&mut s, Act::Roll, &[faces(&[1])]);
    assert_eq!(s.progress().0, 5, "four more");
    // A face pressed on the pad, no Enter before it: the next key typed is a roll again.
    let _ = die(&mut s, Act::Count, &[]);
    let _ = on(&mut s, &demo(), Press::Roll(6));
    typed(&mut s, "3");
    assert_eq!(s.progress().0, 7);
}
