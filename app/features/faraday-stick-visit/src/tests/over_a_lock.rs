//! What the visit carries over a lock beside a waiting write: the last write's receipt, and the
//! names the person gave files For the stick.

use faraday_app_test::{TestView, asked};
use faraday_kernel::{Carried, Feature as _};
use faraday_port::storage::{StorageAnswer, StorageAsk, Written};
use faraday_port::{Answer, Ask as PortAsk};
use faraday_text::Text;

use super::{answered, facts, press_on, run, sha, stick, tick_out};
use crate::{Msg, Press, State, StickVisit};

const BYTES: &[u8] = b"the file's bytes";

/// Write is pressed with the files ticked, and each write answered as written under its own name:
/// the name of each, and whether the disk process was told that the person renamed the file.
fn press_write(state: &mut State, view: &TestView) -> Vec<(String, bool)> {
    let mut sent = Vec::new();
    for change in press_on(state, view, Press::Write).changes {
        for ask in run(state, view, answered(change, BYTES)).asks {
            let (what, reply) = asked(ask);
            let PortAsk::Storage(StorageAsk::Write { name, renamed, .. }) = what else {
                panic!("a write to the stick");
            };
            sent.push((name.as_str().to_owned(), renamed));
            let wrote = Written::Wrote { wrote_as: name };
            let _ = run(
                state,
                view,
                reply(Answer::Storage(StorageAnswer::Written(Ok(wrote)))).0,
            );
        }
    }
    sent
}

/// The visit of the process after a lock of `state`.
fn locked(state: &mut State, view: &TestView) -> State {
    let mut carried = Carried::empty();
    StickVisit::carry(state, &mut carried);
    StickVisit::start(&mut carried, &view.ctx()).0
}

/// The files the last write's receipt names, each with whether it keeps the hash of its bytes.
fn receipt(state: &State) -> Vec<(&str, bool)> {
    let Some(r) = state.last_write() else {
        return Vec::new();
    };
    assert_eq!(r.label.as_str(), "a");
    r.files
        .iter()
        .map(|f| (f.name.as_str(), f.sha == Some(sha(BYTES))))
        .collect()
}

/// Invariant: What the last write put on the stick is still said after a lock, with a public file's hash and never a secret's, and the next write to that stick, the first of its process, replaces it.
/// Regression: The receipt went at the lock, so Files and Home no longer said what the stick holds, and a vault just written there was not unlocked at the pull (`main` kept it).
/// Owner: app
#[test]
fn the_last_writes_receipt_crosses_a_lock_without_a_secrets_hash() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("pub.psbt")
        .with_outbox_named("seed.txt")
        .with_secret_file("seed.txt");
    let mut state = State::new(None);
    let _ = facts(&mut state, &view);
    let secret = view.ctx().view.session.outbox();
    let secret = secret.iter().position(|f| f.name.as_str() == "seed.txt");
    tick_out(&mut state, &view, secret.expect("the secret waits"));
    assert_eq!(press_write(&mut state, &view).len(), 2);
    let mut after = locked(&mut state, &view);
    assert!(after.wrote("pub.psbt") && after.wrote("seed.txt"));
    let mut said = receipt(&after);
    said.sort_unstable();
    assert_eq!(said, [("pub.psbt", true), ("seed.txt", false)]);
    let next = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("next.psbt");
    let _ = facts(&mut after, &next);
    assert_eq!(press_write(&mut after, &next).len(), 1);
    assert_eq!(receipt(&after), [("next.psbt", true)]);
}

/// Invariant: A file For the stick that the person renamed is written as one renamed, after a lock too, and by one write alone: a later stick keeps its own name for that vault.
/// Regression: No write said a file was renamed, so a vault renamed For the stick went over its copy there under the old name.
/// Owner: app
#[test]
fn a_renamed_file_is_written_as_renamed_once_over_a_lock_too() {
    let view = TestView::device()
        .with_sticks(vec![stick("a", false, &[])])
        .with_outbox_named("new.kdbx");
    let mut state = State::new(None);
    let renamed = Msg::OutRenamed {
        from: Text::of("old.kdbx"),
        to: Text::of("new.kdbx"),
    };
    let _ = run(&mut state, &view, renamed);
    let mut after = locked(&mut state, &view);
    let _ = facts(&mut after, &view);
    let told = |renamed| vec![("new.kdbx".to_owned(), renamed)];
    assert_eq!(press_write(&mut after, &view), told(true));
    tick_out(&mut after, &view, 0);
    let mut last = locked(&mut after, &view);
    let _ = facts(&mut last, &view);
    assert_eq!(press_write(&mut last, &view), told(false));
}
