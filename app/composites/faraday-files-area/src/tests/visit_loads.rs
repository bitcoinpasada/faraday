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
    Files, Fx, Msg, Out, Press, State, WORDS, a_stick, copied_then_pulled_in, inbox, pull, pumped,
    said, send, start, stick_id, sticks_changed, visit_presses,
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
    let _ = send(
        &mut state,
        &view,
        Msg::Press(Press::StickVisit(P::InAll(stick_id("a")))),
    );
    let _ = send(
        &mut state,
        &view,
        Msg::Press(Press::StickVisit(P::In(
            stick_id("a"),
            faraday_text::Text::of("seed.txt"),
        ))),
    );
    assert!(visit_presses(&state, &view).contains(&P::CopyLoad(stick_id("a"))));
    let mut fx = send(
        &mut state,
        &view,
        Msg::Press(Press::StickVisit(P::CopyLoad(stick_id("a")))),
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

/// The visit Add a key began for what `wants` says.
fn for_key(wants: faraday_ways_in::Wants) -> State {
    let view = TestView::device();
    let mut state = start(&view);
    let _ = send(
        &mut state,
        &view,
        Msg::ForKey(crate::KeyFor { wants, slot: false }),
    );
    state
}

/// Invariant: A key file imported from Add a key for a described wallet's slot is refused before it loads when its key is none of the wallet's, and the person is told why; the same file imported with no slot waiting loads.
/// Regression: A key file imported for Restore's slot was loaded into the session though it was none of the wallet's keys, where the same words typed were refused (main cd2e42596).
/// Owner: app
#[test]
fn a_key_file_that_is_none_of_the_slots_wallet_is_refused_before_it_loads() {
    use faraday_ways_in::{SlotKey, Wants};
    let other = Wants::Described(vec![SlotKey {
        fingerprint: faraday_bip::keys::Fingerprint([1, 2, 3, 4]),
        key: None,
    }]);
    for (wants, loads) in [(other, false), (Wants::Any, true)] {
        // From Add a key, Import is Import and load.
        let (mut state, pulled, mut fx) = copied_then_pulled_in(for_key(wants), P::Copy);
        let (asked, reply) = changed(fx.changes.remove(0));
        assert!(matches!(
            asked,
            AnyChange::Session(session::Change::ReadFile(_))
        ));
        let bytes = faraday_port::bytes::Bytes::new(WORDS.as_bytes().to_vec());
        let read = reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0;
        let fx = pumped(&mut state, &pulled, read);
        let why = faraday_strings::EN.app_not_wallet_key;
        let told = said(&pulled, &fx).iter().any(|n| n.contains(why));
        let added = fx
            .changes
            .into_iter()
            .any(|c| matches!(changed(c).0, AnyChange::Session(session::Change::AddKey(_))));
        assert_eq!(added, loads, "the key is added");
        assert_eq!(told, !loads, "the person is told why");
    }
}

/// Invariant: Once Add a key's visit is over, left or pulled, a plain Import of another visit brings the key file in and loads nothing at the pull.
/// Regression: Add a key's visit stayed on after it was left, so a file only imported later was loaded as a key.
/// Owner: app
#[test]
fn a_plain_import_after_add_a_keys_visit_loads_nothing() {
    let view = TestView::device();
    let left = {
        let mut state = for_key(faraday_ways_in::Wants::Any);
        let _ = seen(Files::notice(&mut state, &Notice::Left, &view.ctx()));
        state
    };
    let over = copied_then_pulled_in(for_key(faraday_ways_in::Wants::Any), P::Copy).0;
    for state in [left, over] {
        let (_, _, fx) = copied_then_pulled_in(state, P::Copy);
        assert!(fx.changes.is_empty(), "no file is read to load its key");
    }
}
