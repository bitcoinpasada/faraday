//! What the signing composite does with Decode, the one child built.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Carried, Feature, Notice};

use crate::{Body, Msg, Page, Signing, State, body};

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
/// Regression: The composite left Decode marked as not built, so a press on its page was dropped and the page stayed on the files.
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
    for ch in "0100".chars() {
        let _ = Signing::update(&mut state, Msg::Decode(faraday_decode::Msg::Key(ch)), &cx);
    }
    assert_eq!(field(&view, &state).as_deref(), Some("0100"));
    state.at_lock();
    assert_eq!(field(&view, &state), None);
}

/// Invariant: A notice to the composite reaches Decode and not a child that is not built, so leaving its pages drops the field and a hide or a lock stopping does not reach a stub's `todo!()`.
/// Regression: The composite sent every notice to all its children, and the first one panicked in a stub.
/// Owner: app
#[test]
fn a_notice_reaches_decode_only() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let _ = Signing::update(&mut state, decode(faraday_decode::Press::TypeIt), &cx);
    let fx = Signing::notice(&mut state, &Notice::Left, &cx);
    assert!(seen(fx).order.is_empty());
    assert_eq!(field(&view, &state), None);
    let fx = Signing::notice(&mut state, &Notice::Hide, &cx);
    assert!(seen(fx).order.is_empty());
}
