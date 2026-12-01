//! What the keys area does with a child that is not built.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Carried, Feature, FlowMsg, Notice};
use faraday_port::event::Key;

use crate::{Keys, Msg};

/// Invariant: A message to a child of the keys area that is not built is answered with nothing, so a press or a stray message never reaches a stub's `todo!()`.
/// Regression: the composite routed every message to its child, and a message to New key panicked in its stub update.
/// Owner: app
#[test]
fn a_message_to_a_child_that_is_not_built_does_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let fx = Keys::update(&mut state, Msg::KeyGen(FlowMsg::Forward), &cx);
    assert!(seen(fx).order.is_empty());
    assert!(Keys::refuses(&state, &Msg::KeyGen(FlowMsg::Forward), &cx.view).is_none());
}

/// Invariant: A notice to the keys area reaches only the children that are built, so a hide, a leave or a change of what the session holds does not reach a stub's `todo!()`.
/// Regression: the composite broadcast every notice to all its children, and the first notice the device sent to the area panicked.
/// Owner: app
#[test]
fn a_notice_reaches_no_child_that_is_not_built() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    for notice in [Notice::Left, Notice::Hide, Notice::LockStopped] {
        assert!(
            seen(Keys::notice(&mut state, &notice, &cx))
                .order
                .is_empty()
        );
    }
}

/// Invariant: A message for Add a key reaches it and changes what its page draws.
/// Regression: The composite leaves Add a key marked as not built, so a key typed on its page is dropped and the page stays empty.
/// Owner: app
#[test]
fn a_message_reaches_add_a_key() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    assert!(!state.add_key.typed());
    let _ = Keys::update(
        &mut state,
        Msg::AddKey(faraday_add_key::Msg::Key(Key::Char('a'))),
        &cx,
    );
    assert!(state.add_key.typed());
}

/// Invariant: A lock wipes what was typed on Add a key.
/// Regression: The composite's lock does not reach Add a key, so the next person reads a key's words typed there.
/// Owner: app
#[test]
fn a_lock_wipes_add_a_key() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let _ = Keys::update(
        &mut state,
        Msg::AddKey(faraday_add_key::Msg::Key(Key::Char('a'))),
        &cx,
    );
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().any());
    assert!(!state.add_key.typed());
}
