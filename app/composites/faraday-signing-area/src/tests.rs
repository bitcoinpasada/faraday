//! What the signing composite does with its children's messages, notices and scans.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Carried, Feature, Notice, ScanFor};
use faraday_text::secret::SecretText;

use crate::{Body, Msg, Out, Page, Signing, State, body};

/// Whether Decode's field is open on the page the composite draws, and what it holds.
fn field(view: &TestView, state: &State) -> Option<String> {
    view.showing(|v, s| match body(state, Page::Decode, v, s) {
        Body::Decode(faraday_decode::Model::Landing(l)) => l.typed.map(|t| t.text.to_owned()),
        _ => None,
    })
}

fn decode(press: faraday_decode::Press) -> Msg {
    Msg::Decode(press.into())
}

/// Invariant: A message for Decode reaches it: Type it opens the field on the page the composite draws.
/// Regression: The composite dropped what it was sent for Decode, so a press on its page did nothing and the page stayed on the files.
/// Owner: app
#[test]
fn a_message_reaches_decode() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    assert_eq!(field(&view, &state), None);
    let _ = Signing::update(&mut state, decode(faraday_decode::Press::TypeIt), &cx);
    assert_eq!(field(&view, &state), Some(String::new()));
}

/// Invariant: A lock wipes the text typed into Decode's field: nothing of it is held or drawn after.
/// Regression: The composite's lock did not reach Decode, so a mistyped transaction or key stayed in the field for the next person.
/// Owner: app
#[test]
fn a_lock_wipes_what_decode_holds() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let _ = Signing::update(&mut state, decode(faraday_decode::Press::TypeIt), &cx);
    let typed = faraday_text::secret::SecretText::of("0100");
    let _ = Signing::update(
        &mut state,
        Msg::Decode(faraday_decode::Msg::Pasted(typed)),
        &cx,
    );
    assert_eq!(field(&view, &state).as_deref(), Some("0100"));
    state.at_lock();
    assert_eq!(field(&view, &state), None);
}

/// Invariant: A message page's scan is answered to the page that asked, once, and leaving the pages ends the ask: an answer after it goes nowhere.
/// Regression: A scan of a signed message reached Sign a message (or the reverse), or an answer that came after the person left the pages was still taken.
/// Owner: app
#[test]
fn a_message_scan_is_answered_to_its_page_and_ends_when_the_pages_are_left() {
    use crate::state::Asker;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let fx = Signing::update(&mut state, Msg::Asked(ScanFor::Message), &cx);
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Scan(ScanFor::Message)]
    ));
    assert!(matches!(state.scan, Some(Asker::Message)));
    let _ = Signing::update(&mut state, Msg::Asked(ScanFor::CheckMessage), &cx);
    assert!(matches!(state.scan, Some(Asker::CheckMessage)));
    let _ = Signing::notice(&mut state, &Notice::Hide, &cx);
    assert!(state.scan.is_some(), "a hide leaves the ask");
    let _ = Signing::notice(&mut state, &Notice::Left, &cx);
    assert!(state.scan.is_none());
    let _ = Signing::update(&mut state, Msg::Asked(ScanFor::Message), &cx);
    let _ = Signing::update(&mut state, Msg::Scanned(SecretText::of("hello")), &cx);
    assert!(state.scan.is_none(), "the answer is taken once");
}

/// Invariant: Each message page draws its own flow, whichever page the area was last told of: Back or Forward to Sign a message after Check a signed message draws Sign's cards.
/// Regression: Both pages drew the flow of the page last shown by a tile, so Back from Check a signed message showed Check's cards on Sign a message's page.
/// Owner: app
#[test]
fn a_message_page_draws_its_own_flow_after_the_other_was_shown() {
    use faraday_messages::Model as M;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let _ = Signing::update(&mut state, Msg::Show(Page::CheckMessage), &cx);
    let draws = |page| {
        view.showing(|v, s| match body(&state, page, v, s) {
            Body::Message(M::Sign(_)) | Body::CheckMessage(M::Sign(_)) => "sign",
            Body::Message(M::Check(_)) | Body::CheckMessage(M::Check(_)) => "check",
            _ => "other",
        })
    };
    assert_eq!(draws(Page::Message), "sign");
    assert_eq!(draws(Page::CheckMessage), "check");
}

/// Invariant: Decode's Scan is asked up through the composite and its answer comes back to Decode once, its transaction taken apart; an answer with no scan asked is dropped.
/// Regression: The composite carried the ask up but nothing back, so a scanned transaction never reached Decode.
/// Owner: app
#[test]
fn a_scan_answer_comes_back_to_decode_once() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let shown = |state: &State| {
        view.showing(|v, s| {
            matches!(
                body(state, Page::Decode, v, s),
                Body::Decode(faraday_decode::Model::Apart(_))
            )
        })
    };
    let tx = "0100000001c997a5e56e104102fa209c6a852dd90660a20b2d9c352423edce25857fcd3704000000004847304402204e45e16932b8af514961a1d3a1a25fdf3f4f7732e9d624c6c61548ab5fb8cd410220181522ec8eca07de4860a4acdd12909d831cc56cbbac4622082221a8768d1d0901ffffffff0200ca9a3b00000000434104ae1a62fe09c5f51b13905f07f06b99a2f7159b2225f374cd378d71302fa28414e7aab37397f554a7df5f142c21c1b7303b8a0626f1baded5c72a704f7e6cd84cac00286bee0000000043410411db93e1dcdb8a016b49840f8c53bc1eb68a382e97b1482ecad7b148a6909a5cb2e0eaddfb84ccf9744464f82e160bfa9b8b64f9d4c03f999b8643f656b412a3ac00000000";
    // Nothing asked: the answer is dropped.
    let _ = Signing::update(&mut state, Msg::Scanned(SecretText::of(tx)), &cx);
    assert!(!shown(&state));
    // Decode's Scan goes up as the composite's own, then the answer reaches Decode.
    let fx = Signing::update(&mut state, decode(faraday_decode::Press::Scan), &cx);
    let then = seen(fx).thens;
    assert!(matches!(then.as_slice(), [Msg::DecodeAsked(ScanFor::Psbt)]));
    let fx = Signing::update(&mut state, Msg::DecodeAsked(ScanFor::Psbt), &cx);
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Scan(ScanFor::Psbt)]
    ));
    let _ = Signing::update(&mut state, Msg::Scanned(SecretText::of(tx)), &cx);
    assert!(shown(&state));
    // The answer was taken once.
    let _ = Signing::update(&mut state, decode(faraday_decode::Press::Back), &cx);
    let _ = Signing::update(&mut state, Msg::Scanned(SecretText::of(tx)), &cx);
    assert!(!shown(&state));
}

/// Invariant: What Decode is sent, a press included, is withheld from a log and a replay at the composite, as the text it may carry is.
/// Regression: The composite's Decode variant was public, so Decode's withheld message read as public one level up.
/// Owner: app
#[test]
fn what_decode_is_sent_is_never_public() {
    use faraday_kernel::Message;
    assert!(
        Msg::Decode(faraday_decode::Msg::Pasted(SecretText::of("0100")))
            .public()
            .is_none()
    );
}
