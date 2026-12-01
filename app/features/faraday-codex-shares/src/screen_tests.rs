//! The flow's cards as a person sees them: each press here is a button the presented screen
//! draws.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Feature, route};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::event::Key;
use faraday_present::Present;
use faraday_strings::EN;

use crate::{Card, CodexShares, Msg, Press, State};

/// The buttons the screen draws: label, what a press offers.
fn buttons(state: &State, view: &TestView) -> Vec<(String, Offered<Press>)> {
    view.showing(|view, show| {
        let model = <CodexShares as Present>::present(state, view, show);
        model
            .blocks
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Buttons(items) => Some(
                    items
                        .iter()
                        .map(|i| (i.label.as_str().to_owned(), i.offered.clone()))
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect()
    })
}

/// Presses the button the screen labels `label`; false where it is dimmed.
fn tap(state: &mut State, view: &TestView, label: &str) -> bool {
    let found = buttons(state, view)
        .into_iter()
        .find(|(l, _)| l == label)
        .unwrap_or_else(|| panic!("no button {label} on the screen"));
    match found.1 {
        Offered::Yes(p) | Offered::Refused(p, _) => {
            let _ = seen(route::<CodexShares>(state, Msg::from(p), &view.ctx()));
            true
        }
        Offered::No => false,
    }
}

/// Invariant: The Scheme card's Length and Continue are buttons the screen draws, and a press on them sets the length and opens the Identifier card.
/// Regression: A card's controls are drawn with presses the flow does not take, so the card cannot be used from the screen.
/// Owner: app
#[test]
fn the_scheme_card_is_worked_from_its_buttons() {
    let view = TestView::device();
    let mut s = State::new();
    assert!(tap(&mut s, &view, EN.codex32_chars_74));
    assert_eq!(s.make().length().chars(), 74);
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Identifier));
}

/// Invariant: Continue is dimmed on the Identifier card until four characters are typed.
/// Regression: The screen offers Continue with a short identifier, so the press is refused with no sign why.
/// Owner: app
#[test]
fn continue_is_dimmed_until_the_identifier_is_four_characters() {
    let view = TestView::device();
    let mut s = State::new();
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert!(!tap(&mut s, &view, EN.keygen_continue));
    for c in "name".chars() {
        let _ = seen(CodexShares::update(
            &mut s,
            Msg::Key(Key::Char(c)),
            &view.ctx(),
        ));
    }
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Entropy));
}

/// Invariant: The five-dice roller's Roll is drawn on the Characters card with the dice way, and its press starts the roller.
/// Regression: The roller's buttons are not on the screen, so a person cannot start it.
/// Owner: app
#[test]
fn the_roller_is_started_from_its_button() {
    let view = TestView::device();
    let mut s = State::new();
    assert!(tap(&mut s, &view, EN.keygen_continue));
    for c in "name".chars() {
        let _ = seen(CodexShares::update(
            &mut s,
            Msg::Key(Key::Char(c)),
            &view.ctx(),
        ));
    }
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert!(tap(&mut s, &view, EN.codex32_roll_dice));
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Enter));
    assert!(buttons(&s, &view).iter().all(|(l, _)| l != EN.roller_stop));
    assert!(tap(&mut s, &view, EN.roller_roll));
    assert!(buttons(&s, &view).iter().any(|(l, _)| l == EN.roller_stop));
}

/// Invariant: The Enter card draws a key per die face as a pad, a press on one is a secret press that reaches the flow as a withheld `Typed` message, and it enters a roll.
/// Regression: The pad's faces are not drawn, or a face goes to the flow as a loggable `Press`.
/// Owner: app
#[test]
fn a_face_on_the_pad_enters_a_roll_as_a_typed_press() {
    use faraday_organisms::Face;
    let view = TestView::device();
    let mut s = State::new();
    assert!(tap(&mut s, &view, EN.keygen_continue));
    for c in "name".chars() {
        let _ = seen(CodexShares::update(
            &mut s,
            Msg::Key(Key::Char(c)),
            &view.ctx(),
        ));
    }
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert!(tap(&mut s, &view, EN.codex32_roll_dice));
    assert!(tap(&mut s, &view, EN.keygen_continue));
    let faces: Vec<Press> = view.showing(|view, show| {
        let model = <CodexShares as Present>::present(&s, view, show);
        model
            .blocks
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Pad(faraday_organisms::PadModel::Dice { faces, .. }) => Some(
                    faces
                        .iter()
                        .map(|f: &Face<Press>| f.press.clone())
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect()
    });
    let three = faces
        .into_iter()
        .find(|p| *p == Press::Face(3))
        .expect("the pad draws a key for the face 3");
    let msg = Msg::from(three);
    assert!(matches!(msg, Msg::Typed(_)));
    let before = s.make().seq_len();
    let _ = seen(route::<CodexShares>(&mut s, msg, &view.ctx()));
    assert_eq!(s.make().seq_len(), before + 1);
}

/// Invariant: The Sheets card draws a tab for each worksheet and Continue; the Strings card draws Skip, asked twice, and Continue; the Made card draws Check on another device, Lock in and, once the key is loaded, Done, which ends the flow. Each is worked from the buttons the screen draws.
/// Regression: A card past Enter is drawn with a control the flow does not take, so the strings cannot be reached, skipped or locked in from the screen.
/// Owner: app
#[test]
fn the_sheets_strings_and_made_cards_are_worked_from_their_buttons() {
    let view = TestView::device().with_selftest_passed();
    let mut s = crate::tests::made_flow();
    // Sheets: the flow shows the sheets once the strings are made; its tabs are drawn.
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Sheets));
    let tabs: Vec<String> = buttons(&s, &view)
        .into_iter()
        .map(|(l, _)| l)
        .filter(|l| l.len() == 1 && l.chars().all(|c| c.is_ascii_uppercase()))
        .collect();
    assert!(tabs.len() >= 2);
    assert!(tap(&mut s, &view, &tabs[1]));
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Strings));
    // Strings: each string is skipped (a first press asks, a second skips), then Continue.
    let n = s.make().strings().map_or(0, <[_]>::len);
    for _ in 0..n {
        assert!(tap(&mut s, &view, EN.codex32_skip));
        assert!(tap(&mut s, &view, EN.codex32_skip));
    }
    assert_eq!(s.make().open(), Some(Card::Made));
    // Made: Check opens, Lock in asks the session for the key, the answer loads it, Done ends.
    assert!(tap(&mut s, &view, EN.codex32_check_on_another));
    assert!(s.make().check_open());
    let _ = tap(&mut s, &view, EN.keygen_lock_button);
    assert!(!s.make().locked());
    let _ = seen(CodexShares::update(
        &mut s,
        Msg::Loaded(Ok(())),
        &view.ctx(),
    ));
    assert!(s.make().locked());
    assert!(tap(&mut s, &view, EN.keygen_done));
    assert!(!s.open());
}
