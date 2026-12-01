//! What the wallets area does with a child that is not built.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Carried, Feature, FlowMsg, Notice};

use crate::{Msg, Wallets};

/// Invariant: A message to a child of the wallets area that is not built is answered with nothing, so a press or a stray message never reaches a stub's `todo!()`.
/// Regression: the composite routed every message to its child, and a message to Create a wallet panicked in its stub update.
/// Owner: app
#[test]
fn a_message_to_a_child_that_is_not_built_does_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let fx = Wallets::update(&mut state, Msg::Create(FlowMsg::Forward), &cx);
    assert!(seen(fx).order.is_empty());
    assert!(Wallets::refuses(&state, &Msg::Create(FlowMsg::Forward), &cx.view).is_none());
}

/// Invariant: A notice to the wallets area reaches only the children that are built, so a hide, a leave or a change of what the session holds does not reach a stub's `todo!()`.
/// Regression: the composite broadcast every notice to all its children, and the first notice the device sent to the area panicked.
/// Owner: app
#[test]
fn a_notice_reaches_no_child_that_is_not_built() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    for notice in [Notice::Left, Notice::Hide, Notice::LockStopped] {
        assert!(
            seen(Wallets::notice(&mut state, &notice, &cx))
                .order
                .is_empty()
        );
    }
}
