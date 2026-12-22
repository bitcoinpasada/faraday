//! Where a spend came from: the held file it was opened from and the stick Import and sign brought
//! that file in from, both the open spend's own.

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::session::FileKind;
use faraday_kernel::shared::session::{Change, Done};
use faraday_kernel::shared::{AnyChange, Done as Reply};
use faraday_kernel::{FileId, FlowFx, FlowMsg, StepFlow, route};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::FlowPress;
use faraday_testkit::{kits, spend, test_seeds};

use crate::finish_tests::{at_finish, frame};
use crate::sign_tests::{offered_flow, tap_continue};
use crate::{Out, Own, Press, Spend, Step};

/// `own`, which asks for a held file, sent and its read answered with `bytes`.
fn opened_by(mut send: impl FnMut(Own) -> FlowFx<Spend>, own: Own, bytes: &[u8]) {
    for change in seen(send(own)).changes {
        let (any, reply) = changed(change);
        if !matches!(any, AnyChange::Session(Change::TakeFile(_))) {
            continue;
        }
        let (msg, _) = reply(Reply::Session(Done::TakeFile(Ok(Bytes::new(
            bytes.to_vec(),
        )))));
        let FlowMsg::Own(answer) = msg else {
            panic!("the read's answer is the flow's own message");
        };
        let _ = send(answer);
    }
}

/// Invariant: A file that does not open as a spend leaves the open one the stick it came from: Finish's Lock and write still names that stick.
/// Regression: The stick was noted when a file was asked for, not when it opened, so Import and sign of an unreadable file from another stick sent the open spend's results to that one.
/// Owner: app
#[test]
fn a_file_that_does_not_open_leaves_the_open_spend_its_stick() {
    let tv = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_inbox_file("pay-unsigned.psbt", FileKind::Psbt)
        .with_inbox_file("other.psbt", FileKind::Psbt)
        .with_outbox_named("pay-signed.psbt");
    let (first, second) = (FileId::minted(100), FileId::minted(101));
    let (_, cosigned) = spend().expect("the Savings spend");
    let mut s = Spend::new();
    let from = Own::FileFrom(first, Text::of("id:a"));
    opened_by(|m| s.own(m, &tv.ctx()), from, &cosigned);
    at_finish(&mut s);
    for other in [Own::FileFrom(second, Text::of("id:b")), Own::File(second)] {
        opened_by(|m| s.own(m, &tv.ctx()), other, b"no psbt");
        let outs = seen(s.forward(&tv.ctx()).expect("the button is taken")).outs;
        assert!(
            matches!(outs.as_slice(), [Out::LockWrite(_, Some(from))] if from.as_str() == "id:a")
        );
    }
}

/// Invariant: Collect's pick leaves out the very file the spend was opened from, whatever it is called now, and offers another file that has its name.
/// Regression: The spend's own file was known by its name, so a cosigner's copy brought in under it once the first had left Files was missing from the pick, with no way to its signature.
/// Owner: app
#[test]
fn a_cosigners_copy_of_the_spends_own_name_is_offered() {
    let held = |first: &str, second: &str| {
        TestView::demo()
            .with_key(test_seeds()[0])
            .with_loaded_wallet(kits()[0].clone())
            .with_inbox_file(first, FileKind::Psbt)
            .with_inbox_file(second, FileKind::Psbt)
    };
    let tv = held("tx.psbt", "other.psbt");
    let (plain, _) = spend().expect("the Savings spend");
    let mut flow = offered_flow(&tv, plain.clone());
    let send = |m| route::<Spend>(&mut flow, FlowMsg::Own(m), &tv.ctx());
    opened_by(send, Own::File(FileId::minted(100)), &plain);
    while flow.inner().at() != Step::Signers {
        tap_continue(&mut flow, &tv);
    }
    // The first renamed in Files, and a cosigner's copy there under the name it had.
    let later = held("first.psbt", "tx.psbt");
    let _ = route::<Spend>(&mut flow, FlowMsg::Open(Step::Collect), &later.ctx());
    let (hits, _) = frame(&flow, &later, (1600, 1100));
    let offered = |n| hits.contains(&FlowPress::Own(Press::CollectFile(FileId::minted(n))));
    assert!(!offered(100), "the spend's own file");
    assert!(offered(101), "the cosigner's");
}

/// Invariant: Of two files asked for one after the other, only the later one's answer opens a spend; and a file whose spend was cancelled before its answer opens none.
/// Regression: The answer of a file asked for earlier opens over the one the person asked for last, and they review and sign another transaction than the one they picked.
/// Owner: app
#[test]
fn only_the_file_asked_for_last_opens() {
    let tv = TestView::demo()
        .with_inbox_file("first.psbt", FileKind::Psbt)
        .with_inbox_file("second.psbt", FileKind::Psbt);
    let (_, bytes) = spend().expect("the Savings spend");
    let (first, second) = (FileId::minted(100), FileId::minted(101));
    let answer = |id| Own::Taken(id, Ok(Bytes::new(bytes.clone())));
    let mut s = Spend::new();
    for id in [first, second] {
        let _ = s.own(Own::File(id), &tv.ctx());
    }
    let _ = s.own(answer(first), &tv.ctx());
    assert!(s.open().is_none(), "the earlier file");
    let _ = s.own(answer(second), &tv.ctx());
    let source = s.open().map(|o| o.work.spend.source.as_str().to_string());
    assert_eq!(source.as_deref(), Some("second.psbt"));
    let _ = s.own(Own::File(first), &tv.ctx());
    let _ = StepFlow::cancelled(&mut s);
    let _ = s.own(answer(first), &tv.ctx());
    assert!(s.open().is_none(), "a spend cancelled");
}
