//! Send text: what a lock leaves of the text typed and of its code. Receive: a secret that waits
//! for its hold.

use faraday_app_test::TestView;
use faraday_kernel::{AtLock, Carried, Feature, Notice, ScanFor, route};
use faraday_text::secret::SecretText;

use crate::{Msg, Press, Transfer};
use faraday_organisms::content::Block;
use faraday_present::Present;
use faraday_strings::EN;

/// Invariant: A lock leaves Send text with no text, shown as codes or not, and Transfer then holds nothing typed.
/// Regression: What was typed is kept where the lock does not reach, so it is still there after a lock.
/// Owner: app
#[test]
fn a_lock_leaves_no_text() {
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
    assert!(state.holds().typed);
    state.at_lock();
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

const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

/// Invariant: A received file that holds a secret asks for its hold and saves nothing; it is gone, with no save left to press for, once the question is refused or Transfer is left.
/// Regression: A received seed stays in the app's state after Transfer is left, and a later hold saves it.
/// Owner: app
#[test]
fn a_received_secret_is_dropped_at_a_refusal_and_when_the_page_is_left() {
    let view = TestView::demo();
    let cx = view.ctx();
    for leave in [false, true] {
        let mut state = <Transfer as Feature>::start(&mut Carried::empty(), &cx).0;
        let mut scan = faraday_scan_part::State::new();
        let faraday_scan_part::Fed::Whole(whole) =
            scan.feed(cx.compute, ScanFor::Transfer, WIF.as_bytes())
        else {
            panic!("a key is one whole code");
        };
        let _ = route::<Transfer>(&mut state, Msg::Received(whole), &cx);
        assert!(state.holding());
        assert!(state.saved().is_empty());
        if leave {
            let _ = <Transfer as Feature>::notice(&mut state, &Notice::Left, &cx);
        } else {
            let _ = route::<Transfer>(&mut state, Msg::Declined, &cx);
        }
        assert!(!state.holding());
        let _ = route::<Transfer>(&mut state, Msg::Held, &cx);
        assert!(!state.holds().typed);
    }
}
