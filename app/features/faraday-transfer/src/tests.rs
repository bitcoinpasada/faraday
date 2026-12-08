//! Send text: what a lock leaves of the text typed and of its code.

use faraday_app_test::TestView;
use faraday_kernel::{AtLock, Carried, Feature, route};
use faraday_text::secret::SecretText;

use crate::{Msg, Press, Transfer};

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
