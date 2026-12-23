//! What the correction of a typed codex32 string draws, by its presses.

use faraday_app_test::TestView;
use faraday_bip::codex32::UNREADABLE;
use faraday_organisms::content::Block;
use faraday_organisms::{KeyFn, Offered, Pressed, Typing};
use faraday_port::event::{Key, Typed};
use faraday_ways_in::correct::{BoxShown, Correction, Outcome, Press as Fix, Step};

/// BIP 93's vector 2, its share A.
const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";

/// What the form sends: the correction's press, a key typed again, or its field pressed.
#[derive(Clone, PartialEq, Pressed)]
enum P {
    Fix(Fix),
    Key(Typed),
    Field,
}

fn blocks(c: &Correction) -> Vec<Block<'_, P>> {
    let keys = KeyFn::new(Typing::Private, P::Key);
    crate::correction::blocks(c, P::Fix, (keys, Offered::Yes(P::Field)))
}

/// A string of vector 2 with the boxes at `at` (from 1) typed as `?`.
fn unreadable(at: &[usize]) -> String {
    let mut bytes = SHARE_A.as_bytes().to_vec();
    for &i in at {
        bytes[i - 1] = UNREADABLE;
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

/// Invariant: The correction's screen draws the ways on dimmed until every page of pairs was seen, and each way it draws is a button whose press the correction takes.
/// Regression: A way on is drawn live before the pages were seen, or a button the screen draws sends a press the correction ignores.
/// Owner: app
#[test]
fn the_correction_screen_dims_the_ways_on_until_every_page_is_seen() {
    let mut c = proposed(&unreadable(&[12, 14, 20, 25, 30]));
    let ways = |c: &Correction| -> Vec<(String, Offered<P>)> {
        blocks(c)
            .into_iter()
            .filter_map(|b| match b {
                Block::Buttons(items) => Some(items),
                _ => None,
            })
            .flatten()
            .map(|i| (i.label.as_str().to_owned(), i.offered))
            .collect()
    };
    let mistyped = |c: &Correction| {
        ways(c)
            .into_iter()
            .find(|(l, _)| l == faraday_strings::EN.codex32_correct_mistyped)
            .map(|(_, o)| o)
    };
    assert!(matches!(mistyped(&c), Some(Offered::No)));
    let _ = c.press(Fix::Next);
    let Some(Offered::Yes(P::Fix(p))) = mistyped(&c) else {
        panic!("Mistyped is not offered after every page was seen");
    };
    assert!(matches!(c.press(p), Outcome::Stay));
    assert_eq!(c.step(), Some(Step::Retype));
}

/// Invariant: A press on a group of four boxes of the re-entry, drawn as a button, puts the caret on the group's first box typed again, so the next character goes there; a group with none is not offered.
/// Regression: The re-entry's groups took no press, so a box in the middle of the string was reached only by typing through every box before it.
/// Owner: app
#[test]
fn a_press_on_a_group_of_the_reentry_puts_the_caret_in_it() {
    let mut c = proposed(&unreadable(&[12, 14, 15, 25]));
    for _ in 0..5 {
        let _ = c.press(Fix::Next);
    }
    let _ = c.press(Fix::Mistyped);
    assert_eq!(c.step(), Some(Step::Retype));
    let groups = |c: &Correction| -> Vec<Offered<P>> {
        blocks(c)
            .into_iter()
            .filter_map(|b| match b {
                Block::Buttons(items) => Some(items),
                _ => None,
            })
            .flatten()
            .map(|i| i.offered)
            .collect()
    };
    // Group 3 holds boxes 13 to 16: its button is drawn and offered; group 1 (boxes 5 to 8) holds
    // none typed again, so its button is not.
    let drawn = groups(&c);
    assert!(drawn.contains(&Offered::Yes(P::Fix(Fix::Group(3)))));
    assert!(!drawn.contains(&Offered::Yes(P::Fix(Fix::Group(1)))));
    let _ = c.press(Fix::Group(3));
    let _ = c.key(Key::Char('q'));
    assert!(matches!(
        c.box_at(14),
        Some(BoxShown::Typed { ch: b'q', .. })
    ));
    assert!(
        matches!(c.box_at(12), Some(BoxShown::Open { .. })),
        "the first box is still waiting"
    );
}
