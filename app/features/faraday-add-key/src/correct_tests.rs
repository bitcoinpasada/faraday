//! The codex32 form's Suggest corrections, by its presses and keys: what is taken, what is refused,
//! and what a corrected string leaves the key it makes. The strings are BIP 93's vectors with boxes
//! changed.

use faraday_app_test::{TestView, changed, seen};
use faraday_forms::Form;
use faraday_kernel::session::{self, KeyInput, Mark};
use faraday_kernel::{AnyChange, AtLock, Feature, Notice, route};
use faraday_port::event::Key;
use faraday_ways_in::correct::{Press as Fix, Step};

use crate::{AddKey, Msg, Press, State};

/// BIP 93's vector 1, a whole secret, and the same with box 20 mistyped.
const SECRET: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
const MISTYPED: &str = "ms10testsxxxxxxxxxxqxxxxxxxxxxxxxxx4nzvca9cmczlw";

/// The codex32 form open, its tick as `on` says.
fn form(on: bool, view: &TestView) -> State {
    let mut s = State::new();
    let press = Press::Ways(faraday_ways_in::Press::Form(Form::Codex32.code()));
    assert!(send(&mut s, Msg::Press(press), view).is_none());
    if on {
        fix(&mut s, Fix::Tick, view);
    }
    s
}

/// What a message sent the session: the key's strings and what the key carries.
fn send(s: &mut State, msg: Msg, view: &TestView) -> Option<(Vec<String>, Option<Mark>)> {
    let mut fx = seen(route::<AddKey>(s, msg, &view.ctx()));
    let (AnyChange::Session(session::Change::AddKey(add)), _) = changed(fx.changes.pop()?) else {
        panic!("a key is added");
    };
    let mark = add.key.mark();
    let strings = match add.key {
        KeyInput::Corrected(key, _) => *key,
        key => key,
    };
    let KeyInput::Shares(strings) = strings else {
        panic!("codex32 strings are sent");
    };
    let texts = strings.iter().map(|t| t.as_str().to_owned()).collect();
    Some((texts, mark))
}

fn fix(s: &mut State, press: Fix, view: &TestView) {
    assert!(send(s, Msg::Press(Press::Correct(press)), view).is_none());
}

fn typed(s: &mut State, text: &str, view: &TestView) -> Option<(Vec<String>, Option<Mark>)> {
    let mut last = None;
    for c in text.chars() {
        last = send(s, Msg::Key(Key::Char(c)), view);
    }
    last
}

fn enter(s: &mut State, view: &TestView) -> Option<(Vec<String>, Option<Mark>)> {
    send(s, Msg::Key(Key::Enter), view)
}

/// `text` with the boxes at `at` (from 1) marked as unreadable.
fn unreadable(text: &str, at: impl IntoIterator<Item = usize>) -> String {
    let mut bytes = text.as_bytes().to_vec();
    at.into_iter().for_each(|i| bytes[i - 1] = b'?');
    String::from_utf8(bytes).expect("ascii")
}

/// Invariant: A string with one wrong box is sent only once the person has typed the box again as the correction has it, and the key goes with what it carries; a box typed otherwise sends nothing.
/// Regression: A proposal goes in unconfirmed or on another character, or the key of a corrected string is sent as one typed right.
/// Owner: app
#[test]
fn a_wrong_box_typed_again_from_the_paper_sends_the_key_with_its_mark() {
    let view = TestView::device().with_selftest_passed();
    let mut s = form(true, &view);
    typed(&mut s, MISTYPED, &view);
    assert!(enter(&mut s, &view).is_none(), "nothing goes in by itself");
    assert_eq!(s.correction.step(), Some(Step::Pairs));
    // The pairs are no field: the page's keys are theirs, and the re-entry's come by its own.
    assert!(!s.a_field_has_the_keys());
    fix(&mut s, Fix::Mistyped, &view);
    assert!(s.a_field_has_the_keys());
    assert!(typed(&mut s, "q", &view).is_none(), "the box as mistyped");
    assert!(s.correction.differs() && s.parts().count(Form::Codex32) == 0);
    let sent = typed(&mut s, "x", &view);
    assert_eq!(sent, Some((vec![SECRET.to_owned()], Some(Mark::Corrected))));
}

/// Invariant: A damaged paper's string is typed again after its repairs were shown, and one of unreadable boxes alone is taken from the checksum after its caution; each key goes as Repaired.
/// Regression: A key whose string nothing read is sent as one typed again from the paper.
/// Owner: app
#[test]
fn a_repaired_or_unreadable_string_sends_its_key_as_repaired() {
    let view = TestView::device().with_selftest_passed();
    let mut s = form(true, &view);
    typed(&mut s, MISTYPED, &view);
    assert!(enter(&mut s, &view).is_none());
    fix(&mut s, Fix::Damaged, &view);
    fix(&mut s, Fix::Continue, &view);
    let sent = typed(&mut s, "x", &view);
    assert_eq!(sent.map(|(_, mark)| mark), Some(Some(Mark::Repaired)));

    let mut s = form(true, &view);
    typed(&mut s, &unreadable(SECRET, [20, 30]), &view);
    assert!(enter(&mut s, &view).is_none());
    fix(&mut s, Fix::Unreadable, &view);
    let sent = send(&mut s, Msg::Press(Press::Correct(Fix::Take)), &view);
    assert_eq!(sent, Some((vec![SECRET.to_owned()], Some(Mark::Repaired))));
}

/// Invariant: With the tick off a failing string is refused as before and `?` cannot be typed; with it on, a string past the limits gets no proposal, and Check the boxes gives it back as typed.
/// Regression: A correction is offered unasked, or one the checksum does not prove is proposed.
/// Owner: app
#[test]
fn nothing_is_proposed_unasked_or_past_the_limits() {
    let view = TestView::device().with_selftest_passed();
    let mut s = form(false, &view);
    typed(&mut s, "ms1?", &view);
    assert_eq!(
        s.line().as_str(),
        "ms1",
        "no box is marked with the tick off"
    );
    // Turned on it is taken, and turned off again it is not.
    fix(&mut s, Fix::Tick, &view);
    typed(&mut s, "?", &view);
    fix(&mut s, Fix::Tick, &view);
    typed(&mut s, "?", &view);
    assert_eq!(s.line().as_str(), "ms1?");
    let mut s = form(false, &view);
    typed(&mut s, MISTYPED, &view);
    assert!(enter(&mut s, &view).is_none());
    assert!(!s.correction.is_open() && s.problem.is_some());

    // Nine unreadable boxes apart from each other: more than 8, and no run.
    let past = unreadable(SECRET, (10..=26).step_by(2));
    let mut s = form(true, &view);
    typed(&mut s, &past, &view);
    assert!(enter(&mut s, &view).is_none());
    assert!(s.correction.refusal().is_some() && s.correction.step().is_none());
    fix(&mut s, Fix::CheckBoxes, &view);
    assert!(!s.correction.is_open() && s.line().as_str() == past);
}

/// Share A of another set of the vector's identifier.
#[expect(
    clippy::disallowed_methods,
    reason = "a test makes its own strings; nothing here is a person's key"
)]
fn another_a() -> String {
    let whole = faraday_bip::codex32::Codex32::from_seed(2, *b"name", &[7; 16]).expect("a secret");
    let set = whole.split(2, 3, &[5; 64]).expect("a split");
    let a = set.iter().find(|s| s.share_index() == b'a');
    a.expect("share A").encode().as_str().to_owned()
}

/// Invariant: A corrected string of a set keeps its mark when it takes the place of the one held at its index, and when the page is left and opened again; the tick is off by then. A lock leaves neither the strings nor the proposal.
/// Regression: The key of a corrected string goes unmarked after Replace, or after the page was left between two strings.
/// Owner: app
#[test]
fn a_corrected_string_keeps_its_mark_until_its_key_is_sent() {
    const A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
    const C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
    let other = another_a();
    let view = TestView::device().with_selftest_passed();
    let mut s = form(true, &view);
    typed(&mut s, &other, &view);
    assert!(enter(&mut s, &view).is_none());
    typed(&mut s, &unreadable(A, [20]), &view);
    assert!(enter(&mut s, &view).is_none());
    fix(&mut s, Fix::Unreadable, &view);
    fix(&mut s, Fix::Take, &view);
    assert!(s.clash.is_some(), "another string is in at index A");
    assert_eq!(s.correction.key_mark(), None, "not in yet");
    assert!(send(&mut s, Msg::Press(Press::Replace), &view).is_none());

    let _ = AddKey::notice(&mut s, &Notice::Left, &view.ctx());
    assert!(!s.correction.on(), "the tick is off for the next visit");
    typed(&mut s, C, &view);
    let sent = enter(&mut s, &view);
    let both = vec![A.to_owned(), C.to_owned()];
    assert_eq!(sent, Some((both, Some(Mark::Repaired))));

    let mut s = form(true, &view);
    typed(&mut s, MISTYPED, &view);
    assert!(enter(&mut s, &view).is_none());
    assert!(s.correction.is_open() && AtLock::holds(&s).typed);
    s.at_lock();
    assert!(!s.correction.is_open() && !s.correction.on() && !s.holds_any());
}

/// Invariant: A string with more wrong boxes than BIP 93 lets be found is refused and none is proposed.
/// Regression: Five wrong boxes are "corrected" into another valid string.
/// Owner: app
#[test]
fn more_wrong_boxes_than_can_be_found_are_refused() {
    let view = TestView::device().with_selftest_passed();
    let mut wrong = SECRET.as_bytes().to_vec();
    [12, 18, 23, 29, 34]
        .into_iter()
        .for_each(|i| wrong[i] = b'q');
    let wrong = String::from_utf8(wrong).expect("ascii");
    let mut s = form(true, &view);
    typed(&mut s, &wrong, &view);
    assert!(enter(&mut s, &view).is_none());
    assert!(s.correction.refusal().is_some() && s.correction.step().is_none());
    assert_eq!(s.parts().count(Form::Codex32), 0);
}

/// Invariant: A corrected string whose key is not the one the form was opened for is refused like any other, and nothing is sent.
/// Regression: A corrected string goes past the check of the slot it was typed for.
/// Owner: app
#[test]
fn a_corrected_string_of_another_key_is_refused_for_the_slot() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    let begun = crate::Begin::for_signer_check([1, 2, 3, 4], true);
    assert!(send(&mut s, Msg::Begin(begun), &view).is_none());
    assert!(send(&mut s, Msg::FormKept(Form::Codex32.code()), &view).is_none());
    fix(&mut s, Fix::Tick, &view);
    typed(&mut s, MISTYPED, &view);
    assert!(enter(&mut s, &view).is_none());
    fix(&mut s, Fix::Mistyped, &view);
    assert!(typed(&mut s, "x", &view).is_none(), "nothing is sent");
    assert!(matches!(
        s.problem,
        Some(crate::state::Problem::WrongKey { .. })
    ));
}

/// Invariant: With a string of a set in, one typed with a wrong identifier box is told that those boxes are the set's, and no change to them is proposed.
/// Regression: The form offered no string of the set to the correction, so the person was asked to change a box the set fixes, or a string of another set was made of it.
/// Owner: app
#[test]
fn the_boxes_the_set_fixes_are_never_proposed() {
    use faraday_bip::codex32::Refusal;
    const A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
    // Share C with box 6 mistyped: "name" typed "nqme".
    const C: &str = "ms12nqmecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
    let view = TestView::device().with_selftest_passed();
    let mut s = form(true, &view);
    typed(&mut s, A, &view);
    assert!(enter(&mut s, &view).is_none());
    typed(&mut s, C, &view);
    assert!(enter(&mut s, &view).is_none());
    assert_eq!(s.correction.step(), None, "nothing is proposed");
    let refused = s.correction.refusal().map(|(why, _)| why);
    assert_eq!(refused, Some(Refusal::HeaderFixed));
    assert_eq!(s.parts().count(Form::Codex32), 1);
}
