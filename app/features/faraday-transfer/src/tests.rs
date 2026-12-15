//! Send text: what a lock leaves of the text typed and of its code.

use faraday_app_test::TestView;
use faraday_kernel::{AtLock, Carried, Feature, route};
use faraday_text::secret::SecretText;

use crate::{Msg, Press, Transfer};
use faraday_organisms::content::Block;
use faraday_present::Present;
use faraday_strings::EN;

/// Invariant: A lock leaves Send text with no text and no code of it, and Transfer then holds nothing typed.
/// Regression: The text's code is held where the lock does not reach, so what was typed is still shown as a code after a lock.
/// Owner: app
#[test]
fn a_lock_leaves_no_text_and_no_code_of_it() {
    let view = TestView::demo();
    let cx = view.ctx();
    let mut state = <Transfer as Feature>::start(&mut Carried::empty(), &cx).0;
    let text = SecretText::of("lunch at noon, send it to the bakery");
    let _ = route::<Transfer>(
        &mut state,
        Msg::Field(faraday_text_field::Msg::Fill(text)),
        &cx,
    );
    let _ = route::<Transfer>(&mut state, Msg::Press(Press::Show), &cx);
    assert!(state.code().is_some());
    assert!(state.holds().typed);
    state.at_lock();
    assert!(state.code().is_none());
    assert!(state.text().is_empty());
    assert!(!state.holds().typed);
}

/// The line drawn under Send text's field for `text`, or none.
fn line_under(text: &str) -> Option<String> {
    let view = TestView::demo();
    let cx = view.ctx();
    let mut state = <Transfer as Feature>::start(&mut Carried::empty(), &cx).0;
    let _ = route::<Transfer>(
        &mut state,
        Msg::Field(faraday_text_field::Msg::Fill(SecretText::of(text))),
        &cx,
    );
    view.showing(|v, show| {
        <Transfer as Present>::present(&state, v, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Field(f) => Some(f.error.map(|e| e.as_str().to_string())),
                _ => None,
            })
            .flatten()
    })
}

/// Invariant: Send text refuses 40 hex digits, the length of a seed's entropy, with the line for hex of a seed's length, and does not name it a CompactSeedQR.
/// Regression: Bare hex of a seed's length was refused as a CompactSeedQR, so the person looked for a code that was never there (main 078d38150).
/// Owner: app
#[test]
fn hex_of_a_seeds_length_is_refused_as_hex_not_as_a_compact_seedqr() {
    let line = line_under(&"ab".repeat(20)).expect("a refusal line is drawn");
    assert_eq!(line, EN.transfer_text_seed_hex);
    assert!(!line.contains(EN.read_compact_seedqr), "{line}");
}
