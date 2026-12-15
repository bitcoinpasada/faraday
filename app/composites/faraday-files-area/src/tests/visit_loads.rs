//! The stick visit's Load: files its Import and load brought before the self-test passed, kept at
//! the pull, load once the self-test has passed, by the Inbox's loader and with no second "Stick
//! removed".

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::session::{self, Arrival, Arrived, FileKind};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{FactsChanged, Feature, Notice};
use faraday_port::Answer;
use faraday_port::storage::StorageAnswer;
use faraday_stick_visit::Press as P;

use super::{
    Files, Fx, Msg, Out, Press, WORDS, a_stick, inbox, pull, pumped, said, send, start,
    sticks_changed, visit_presses,
};

/// Invariant: A key file Import and load brought while the self-test had not passed is not loaded at the pull, which says "Stick removed" alone; once the self-test has passed, the Inbox's loader reads the file and adds its key, and nothing says "Stick removed" again.
/// Regression: The visit's hand-on of kept loads reached the Files composite as an out it did not take, so a key brought before the self-test passed stayed unloaded in the Inbox for good.
/// Owner: app
#[test]
fn a_key_brought_before_the_self_test_passed_loads_when_it_passes() {
    let view = TestView::device()
        .with_sticks(vec![a_stick("a", false, &[("seed.txt", 20)])])
        .with_inbox_file("seed.txt", FileKind::Words);
    let waiting = TestView::device().with_inbox_file("seed.txt", FileKind::Words);
    let passed = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("seed.txt", FileKind::Words);
    let id = inbox(&view)[0];
    let mut state = start(&TestView::device());
    sticks_changed(&mut state, &view);
    let _ = send(&mut state, &view, Msg::Press(Press::StickVisit(P::InAll)));
    let _ = send(&mut state, &view, Msg::Press(Press::StickVisit(P::In(0))));
    assert!(visit_presses(&state, &view).contains(&P::CopyLoad));
    let mut fx = send(
        &mut state,
        &view,
        Msg::Press(Press::StickVisit(P::CopyLoad)),
    );
    let (_, reply) = faraday_app_test::asked(fx.asks.remove(0));
    let bytes = faraday_port::bytes::Bytes::new(WORDS.as_bytes().to_vec());
    let mut fx = pumped(
        &mut state,
        &view,
        reply(Answer::Storage(StorageAnswer::Read(Ok(bytes)))).0,
    );
    let (_, reply) = changed(fx.changes.remove(0));
    let kept = Done::Session(session::Done::PutInbox(Ok(Arrived {
        file: id,
        name: faraday_text::Text::of("seed.txt"),
        how: Arrival::Listed,
    })));
    let _ = pumped(&mut state, &view, reply(kept).0);

    // The stick is pulled before the self-test passed: no key loads, "Stick removed" is said.
    let fx = pull(&mut state, &waiting);
    assert!(fx.changes.is_empty());
    assert_eq!(said(&waiting, &fx), ["Stick removed"]);

    // The self-test passes: the next fact hands the kept file on to load.
    let mut fx = later(&mut state, &passed);
    assert_eq!(fx.changes.len(), 1, "the file is read for its key");
    let (asked, reply) = changed(fx.changes.remove(0));
    assert!(matches!(
        asked,
        AnyChange::Session(session::Change::ReadFile(_))
    ));
    let bytes = faraday_port::bytes::Bytes::new(WORDS.as_bytes().to_vec());
    let mut fx = pumped(
        &mut state,
        &passed,
        reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0,
    );
    let (asked, reply) = changed(fx.changes.remove(0));
    assert!(matches!(
        asked,
        AnyChange::Session(session::Change::AddKey(_))
    ));
    let fx = pumped(
        &mut state,
        &passed,
        reply(Done::Session(session::Done::AddKey(Ok(
            faraday_kernel::KeyId::minted(1),
        ))))
        .0,
    );
    assert!(
        said(&passed, &fx)
            .iter()
            .all(|s| !s.contains("Stick removed")),
        "the stick went before: {:?}",
        said(&passed, &fx)
    );
    // And once only: the next fact hands on nothing.
    assert!(later(&mut state, &passed).changes.is_empty());
}

/// A fact of the clock, the session as `view` holds it, with what the composite sends itself
/// delivered too.
fn later(state: &mut super::State, view: &TestView) -> Fx {
    let mut fx = seen(Files::notice(
        state,
        &Notice::Facts(FactsChanged::Time),
        &view.ctx(),
    ));
    let mut queue: std::collections::VecDeque<Msg> = std::mem::take(&mut fx.thens).into();
    while let Some(msg) = queue.pop_front() {
        let mut then = send(state, view, msg);
        queue.extend(std::mem::take(&mut then.thens));
        fx.changes.append(&mut then.changes);
        fx.notes.append(&mut then.notes);
        fx.outs.append(&mut then.outs);
    }
    assert!(!fx.outs.iter().any(|o| matches!(o, Out::Pulled)));
    fx
}
