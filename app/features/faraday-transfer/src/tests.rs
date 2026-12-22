//! Send text: what a lock leaves of the text typed and of its code. Receive: a secret that waits
//! for its hold.

use faraday_app_test::{Seen, TestView, answer, seen};
use faraday_kernel::{AtLock, Carried, Feature, Notice, ScanFor, route};
use faraday_port::Answer;
use faraday_port::host::HostAnswer;
use faraday_scan_part::Receive;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::{Msg, Out, Press, State, Transfer};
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

fn started(view: &TestView) -> State {
    <Transfer as Feature>::start(&mut Carried::empty(), &view.ctx()).0
}

fn run(state: &mut State, msg: Msg, view: &TestView) -> Seen<Msg, Out> {
    seen(route::<Transfer>(state, msg, &view.ctx()))
}

/// The whole file one code reads as, on a scan of its own.
fn whole(code: &[u8], view: &TestView) -> Msg {
    let mut scan = faraday_scan_part::State::new();
    match scan.feed(view.ctx().compute, ScanFor::Transfer, code) {
        faraday_scan_part::Fed::Whole(whole) => Msg::Received(whole),
        _ => panic!("one whole code"),
    }
}

/// What Receive says, if anything.
fn said(r: &Seen<Msg, Out>) -> Option<&Receive> {
    r.outs.iter().find_map(|o| match o {
        Out::Said(line) => Some(line),
        _ => None,
    })
}

/// Invariant: What Receive says when a code comes round again is of that code's file: a save that ends after another file was taken is said, and is not taken for the other's.
/// Regression: The computer finished saving one file while the next, a key, waited for its hold; the key declined and its code still before the camera, Receive answered it with Saved.
/// Owner: app
#[test]
fn a_save_that_ends_late_is_not_said_of_the_file_taken_after_it() {
    let view = TestView::demo();
    let mut state = started(&view);
    let mut first = run(&mut state, whole(b"lunch at noon", &view), &view);
    let save = first.asks.pop().expect("the first file saved");
    let r = run(&mut state, whole(WIF.as_bytes(), &view), &view);
    assert!(r.asks.is_empty() && state.holding());
    let path = Ok(Text::of("/downloads/received-1.txt"));
    let done = answer(save, Answer::Host(HostAnswer::Saved(path)));
    let r = run(&mut state, done, &view);
    assert!(matches!(said(&r), Some(Receive::Saved(_))));
    let _ = run(&mut state, Msg::Declined, &view);
    let r = run(&mut state, whole(WIF.as_bytes(), &view), &view);
    assert!(said(&r).is_none() && r.asks.is_empty());
}

/// Invariant: Clear leaves the field empty, though the clipboard answers a Paste pressed before it.
/// Regression: The text cleared came back by itself when a slow clipboard answered.
/// Owner: app
#[test]
fn a_paste_answered_after_clear_changes_nothing() {
    let view = TestView::demo();
    let mut state = started(&view);
    let fill = faraday_text_field::Msg::Fill(SecretText::of("typed"));
    let _ = run(&mut state, Msg::Field(fill), &view);
    let mut r = run(&mut state, Msg::Press(Press::Paste), &view);
    let paste = r.asks.pop().expect("the clipboard asked");
    let _ = run(&mut state, Msg::Press(Press::Clear), &view);
    let text = Ok(SecretText::of("pasted"));
    let _ = run(&mut state, answer(paste, Answer::Clipboard(text)), &view);
    assert!(state.text().is_empty());
}
