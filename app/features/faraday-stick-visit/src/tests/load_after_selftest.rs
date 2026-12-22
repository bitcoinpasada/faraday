//! Import and load before the self-test passed: what it brought is kept at the pull, when keys
//! may not load yet, and handed on to load once the self-test has passed.

use faraday_app_test::{Seen, TestView, seen};
use faraday_kernel::session::FileKind;
use faraday_kernel::{FactsChanged, Feature, FileId, Notice};

use super::{facts, press_on, put_answered, read_answered, run, stick};
use crate::{Msg, Out, Press, State, StickVisit};

/// The files the pull handed on to load, and the files handed on to load later.
fn loads(s: &Seen<Msg, Out>) -> (Option<Vec<FileId>>, Option<Vec<FileId>>) {
    let pulled = s.outs.iter().find_map(|o| match o {
        Out::Pulled { load, .. } => Some(load.clone()),
        _ => None,
    });
    let later = s.outs.iter().find_map(|o| match o {
        Out::Load(load) => Some(load.clone()),
        _ => None,
    });
    (pulled, later)
}

/// A second of the clock passes, the view as `view` stands.
fn tick(state: &mut State, view: &TestView) -> Seen<Msg, Out> {
    seen(StickVisit::notice(
        state,
        &Notice::Facts(FactsChanged::Time),
        &view.ctx(),
    ))
}

/// Import and load is pressed on the stick's one key file, read and put in the Inbox, and the
/// stick is pulled with the self-test as `pulled` has it. The visit and what the pull did.
fn imported_and_pulled(pulled: &TestView) -> (State, Seen<Msg, Out>, FileId) {
    let files = [("k.txt", 20)];
    let arrival = TestView::device().with_sticks(vec![stick("a", false, &files)]);
    let held = TestView::device()
        .with_sticks(vec![stick("a", false, &files)])
        .with_inbox_file("k.txt", FileKind::Words);
    let file = held.ctx().view.session.inbox()[0].id;
    let mut state = State::new(None);
    let _ = facts(&mut state, &arrival);
    let mut pressed = press_on(&mut state, &arrival, Press::CopyLoad);
    let mut read = run(
        &mut state,
        &arrival,
        read_answered(pressed.asks.remove(0), b"words"),
    );
    let put = put_answered(read.changes.remove(0), file);
    let _ = run(&mut state, &held, put);
    let pull = facts(&mut state, pulled);
    (state, pull, file)
}

/// Invariant: A key file Import and load brought while the self-test had not passed is not dropped at the pull: the pull hands on nothing to load, and the file is handed on to load, once, at the first moment after the self-test passed while the Inbox still holds it; with the self-test passed at the pull it is handed on then, and nothing later.
/// Regression: Keys may load only once the self-test passed, so a key or wallet brought before it passed was left unloaded in the Inbox when the stick was pulled.
/// Owner: app
#[test]
fn a_key_brought_before_the_self_test_passed_loads_once_it_passes() {
    let waiting = TestView::device().with_inbox_file("k.txt", FileKind::Words);
    let passed = TestView::device()
        .with_inbox_file("k.txt", FileKind::Words)
        .with_selftest_passed();
    let (mut state, pull, file) = imported_and_pulled(&waiting);
    assert_eq!(loads(&pull), (Some(Vec::new()), None));
    assert_eq!(loads(&tick(&mut state, &waiting)), (None, None));
    assert_eq!(loads(&tick(&mut state, &passed)), (None, Some(vec![file])));
    assert_eq!(loads(&tick(&mut state, &passed)), (None, None));
    // With the self-test passed at the pull, the pull hands it on and nothing waits.
    let (mut state, pull, file) = imported_and_pulled(&passed);
    assert_eq!(loads(&pull), (Some(vec![file]), None));
    assert_eq!(loads(&tick(&mut state, &passed)), (None, None));
    // A file the Inbox no longer holds when the self-test passes is not handed on.
    let (mut state, _, _) = imported_and_pulled(&waiting);
    let gone = TestView::device().with_selftest_passed();
    assert_eq!(loads(&tick(&mut state, &gone)), (None, None));
}
