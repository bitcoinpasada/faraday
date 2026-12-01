//! The scan feature: what a code read in the scan's stream does, and what a late or foreign one
//! does not.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Carried, Feature, ScanFor};
use faraday_port::AskId;
use faraday_port::bytes::Bytes;
use faraday_text::secret::SecretText;

use crate::{Msg, Out, Scan, State};

const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                     abandon abandon about";

fn stream(n: u32) -> AskId {
    AskId { generation: 1, n }
}

fn code(text: &str) -> Bytes {
    Bytes::new(text.as_bytes().to_vec())
}

fn started(view: &TestView) -> State {
    let cx = view.ctx();
    let mut carried = Carried::empty();
    <Scan as Feature>::start(&mut carried, &cx).0
}

fn send(state: &mut State, view: &TestView, msg: Msg) -> Vec<Out> {
    let cx = view.ctx();
    seen(<Scan as Feature>::update(state, msg, &cx)).outs
}

fn read_text(outs: &[Out]) -> Option<&str> {
    outs.iter().find_map(|o| match o {
        Out::Read(t) => Some(t.as_str()),
        Out::Camera(_) => None,
    })
}

/// Invariant: A code of the stream the scan reads is taken: a seed read for a key scan goes to the asker as text and the camera goes off; a code of any other stream, one that comes before the camera named its stream and one after the scan has ended is dropped and says nothing.
/// Regression: A late code of an earlier stream answers a scan that has since been asked again, or a code after the scan ended reaches the asker.
/// Owner: app
#[test]
fn a_code_is_taken_only_from_the_stream_the_scan_reads() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let outs = send(&mut s, &view, Msg::Ask(ScanFor::Key));
    assert!(matches!(outs.as_slice(), [Out::Camera(true)]));
    // The camera has not named its stream yet.
    assert!(
        send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(1),
                code: code(WORDS)
            }
        )
        .is_empty()
    );
    let _ = send(&mut s, &view, Msg::Streaming(stream(2)));
    // Another stream's code is dropped.
    assert!(
        send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(1),
                code: code(WORDS)
            }
        )
        .is_empty()
    );
    let outs = send(
        &mut s,
        &view,
        Msg::Code {
            stream: stream(2),
            code: code(WORDS),
        },
    );
    assert_eq!(read_text(&outs), Some(WORDS));
    assert!(outs.iter().any(|o| matches!(o, Out::Camera(false))));
    // The scan is over: the same stream's next code is late.
    assert!(
        send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(2),
                code: code(WORDS)
            }
        )
        .is_empty()
    );
}

/// Invariant: A scan asked again after an earlier one starts from nothing: the earlier scan's stream is forgotten, so its code is dropped.
/// Regression: A code of the first scan's stream is taken by the scan asked for next.
/// Owner: app
#[test]
fn a_scan_asked_again_forgets_the_stream_of_the_one_before() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let _ = send(&mut s, &view, Msg::Ask(ScanFor::Key));
    let _ = send(&mut s, &view, Msg::Streaming(stream(1)));
    let _ = send(&mut s, &view, Msg::Ask(ScanFor::Key));
    assert!(
        send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(1),
                code: code(WORDS)
            }
        )
        .is_empty()
    );
}

/// Invariant: A code the scan names a secret and does not take (a seed read for a file) leaves the camera on and sends nothing up; a code the ask does not take is shown as a card with the camera off, and a lock drops the card with the code on it.
/// Regression: A seed read for a file reaches the asker, or a card with a seed on it survives a lock.
/// Owner: app
#[test]
fn a_code_the_ask_does_not_take_is_refused_or_carded_and_a_lock_drops_it() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let _ = send(&mut s, &view, Msg::Ask(ScanFor::File));
    let _ = send(&mut s, &view, Msg::Streaming(stream(1)));
    let outs = send(
        &mut s,
        &view,
        Msg::Code {
            stream: stream(1),
            code: code(WORDS),
        },
    );
    assert!(outs.is_empty());
    assert!(s.read().note().is_some());
    // A PSBT scan reading a plain note: not taken, so the card stands in the picture's place.
    let _ = send(&mut s, &view, Msg::Ask(ScanFor::Psbt));
    let _ = send(&mut s, &view, Msg::Streaming(stream(2)));
    let outs = send(
        &mut s,
        &view,
        Msg::Code {
            stream: stream(2),
            code: code("a note, not a PSBT"),
        },
    );
    assert!(matches!(outs.as_slice(), [Out::Camera(false)]));
    assert!(s.read().card().is_some());
    assert!(s.holds().typed);
    s.at_lock();
    assert!(s.read().card().is_none());
    assert!(!s.open());
}

/// Invariant: What a person sees of the text the decoder read through the old route is unchanged: the camera goes off and the text goes up.
/// Regression: The parent that asked for a scan is never answered.
/// Owner: app
#[test]
fn read_text_goes_up_and_the_camera_goes_off() {
    let view = TestView::device();
    let mut s = started(&view);
    let _ = send(&mut s, &view, Msg::Ask(ScanFor::Text));
    let outs = send(&mut s, &view, Msg::Read(SecretText::of("abc")));
    assert_eq!(read_text(&outs), Some("abc"));
    assert!(outs.iter().any(|o| matches!(o, Out::Camera(false))));
}
