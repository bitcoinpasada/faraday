//! The correction of a typed codex32 string: what it offers and what it takes.

use faraday_app_test::TestView;
use faraday_bip::codex32::Refusal as Decoded;
use faraday_kernel::session::Mark;
use faraday_port::event::Key;

use crate::correct::{Correction, Outcome, Press as Fix, Step};

/// BIP 93's vector 2, its share A.
const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";

/// A string of vector 2 with the boxes at `at` (from 1) typed as `?`.
fn unreadable(at: &[usize]) -> String {
    let mut bytes = SHARE_A.as_bytes().to_vec();
    for &i in at {
        bytes[i - 1] = b'?';
    }
    String::from_utf8(bytes).expect("ascii")
}

/// The correction on with a proposal for `text`.
fn proposed(text: &str) -> Correction {
    let mut c = Correction::new();
    let _ = c.press(Fix::Tick);
    let view = TestView::device();
    let _ = c.offer(view.ctx().compute, text, None);
    c
}

fn retype(c: &mut Correction, chars: &[u8]) -> Outcome {
    let mut last = Outcome::Stay;
    for &b in chars {
        last = c.key(Key::Char(char::from(b)));
    }
    last
}

/// Invariant: With the tick off nothing is decoded and the string is left to the form as typed.
/// Regression: The correction decodes a string the person did not ask it to, or shows a proposal with the tick off.
/// Owner: app
#[test]
fn the_correction_is_off_until_ticked() {
    let view = TestView::device();
    let mut c = Correction::new();
    let bad = unreadable(&[20]);
    let _ = c.offer(view.ctx().compute, &bad, None);
    assert!(!c.is_open() && !c.on());
    // A string that holds is the form's with the tick on, too.
    let _ = c.press(Fix::Tick);
    let _ = c.offer(view.ctx().compute, SHARE_A, None);
    assert!(!c.is_open());
    // Turned off, what is shown closes.
    let _ = c.offer(view.ctx().compute, &bad, None);
    assert!(c.is_open());
    let _ = c.press(Fix::Tick);
    assert!(!c.is_open());
}

/// Invariant: A corrected string is offered only where the checksum proves it: every page of pairs is seen before a way on, the changed boxes are typed again from the paper, and only an exact match is taken, as Corrected; a wrong one is cleared and nothing is taken.
/// Regression: A proposal is applied unseen or on a wrong retype, so a string the paper does not carry goes in.
/// Owner: app
#[test]
fn a_proposal_is_taken_only_on_an_exact_retype() {
    // Five unreadable boxes: five pairs, two pages.
    let mut c = proposed(&unreadable(&[12, 14, 20, 25, 30]));
    assert_eq!(c.step(), Some(Step::Pairs));
    assert_eq!(c.page(), Some((0, 2)));
    // Mistyped waits until the second page was seen.
    assert!(matches!(c.press(Fix::Mistyped), Outcome::Stay));
    assert_eq!(c.step(), Some(Step::Pairs));
    let _ = c.press(Fix::Next);
    let _ = c.press(Fix::Previous);
    let _ = c.press(Fix::Next);
    let _ = c.press(Fix::Mistyped);
    assert_eq!(c.step(), Some(Step::Retype));
    let now: Vec<u8> = c.edits().iter().map(|e| e.now()).collect();
    assert_eq!(now.len(), 5);
    // A wrong retype: cleared, differs, nothing taken.
    let wrong: Vec<u8> = now
        .iter()
        .map(|&b| if b == b'q' { b'p' } else { b'q' })
        .collect();
    assert!(matches!(retype(&mut c, &wrong), Outcome::Stay));
    assert!(c.differs());
    assert_eq!(c.retyped(), (0, 5));
    // The exact retype from the paper is taken, as Corrected.
    let Outcome::Take(taken) = retype(&mut c, &now) else {
        panic!("not taken");
    };
    assert_eq!((taken.text(), taken.mark()), (SHARE_A, Mark::Corrected));
    assert!(!c.is_open());
}

/// Invariant: Unreadable on the paper is offered only where every changed box was marked `?`, and what it takes is marked Repaired; a box misread rather than unreadable is not offered it.
/// Regression: A string with a wrong box is taken from the checksum without the person reading the paper, or is marked as corrected.
/// Owner: app
#[test]
fn unreadable_is_offered_only_for_unreadable_boxes() {
    let mut c = proposed(&unreadable(&[12, 20]));
    assert!(c.offers_unreadable());
    let _ = c.press(Fix::Unreadable);
    assert_eq!(c.step(), Some(Step::FromChecksum));
    let Outcome::Take(taken) = c.press(Fix::Take) else {
        panic!("not taken");
    };
    assert_eq!((taken.text(), taken.mark()), (SHARE_A, Mark::Repaired));
    // One box misread and one unreadable: not offered.
    let mut bytes = unreadable(&[20]).into_bytes();
    bytes[11] = if bytes[11] == b'q' { b'p' } else { b'q' };
    let mut c = proposed(&String::from_utf8(bytes).expect("ascii"));
    assert!(c.is_open() && !c.offers_unreadable());
    let _ = c.press(Fix::Unreadable);
    assert_eq!(c.step(), Some(Step::Pairs));
}

/// Invariant: More unreadable boxes than the checksum fills is refused with its bound, and Check the boxes hands the entry back as typed.
/// Regression: A string with too many boxes unreadable gets a guessed proposal.
/// Owner: app
#[test]
fn too_many_unreadable_boxes_are_refused() {
    // Nine boxes in a run fill from the checksum with a caution first.
    let nine: Vec<usize> = (10..=18).collect();
    let mut c = proposed(&unreadable(&nine));
    assert_eq!(c.step(), Some(Step::Caution));
    assert!(c.assumes_the_rest());
    let _ = c.press(Fix::Continue);
    assert_eq!(c.step(), Some(Step::Pairs));
    // A run longer than the checksum fills is refused.
    let many: Vec<usize> = (10..=23).collect();
    let mut c = proposed(&unreadable(&many));
    let Some((refusal, len)) = c.refusal() else {
        panic!("not refused");
    };
    assert!(matches!(refusal, Decoded::TooManyUnreadable), "{len}");
    assert_eq!(Correction::run_bound(len), 13);
    assert!(matches!(c.press(Fix::CheckBoxes), Outcome::Edit));
    assert!(!c.is_open());
}
