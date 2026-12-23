//! Finish's Lock and write: what is kept for the lock and for which stick, what gives it up, and
//! the card the page ends on once the files are on the stick (`main`'s `finish.rs`).

use faraday_app_test::{Seen, TestView};
use faraday_kernel::{Carried, CarryValue as _, Feature as _};
use faraday_present::Present as _;
use faraday_text::Text;

use super::{answered, facts, run, sha, stick};
use crate::wait::WriteWait;
use crate::{Msg, Out, Press, State, StickVisit};

/// Whether the visit asked its parent the lock.
fn locks(s: &Seen<Msg, Out>) -> bool {
    s.outs.iter().any(|o| matches!(o, Out::Lock))
}

/// A view with the spend's two results in the Outbox, and these sticks in.
fn results(sticks: &[&str]) -> TestView {
    TestView::device()
        .with_sticks(sticks.iter().map(|s| stick(s, false, &[])).collect())
        .with_outbox_named("pay-final.txn")
        .with_outbox_named("pay-signed.psbt")
}

/// Lock and write pressed and its hashes answered: whether the lock was asked before the last
/// hash came, and once it had.
fn pressed(state: &mut State, view: &TestView, from: Option<&str>) -> (bool, bool) {
    let names = ["pay-final.txn", "pay-signed.psbt"].map(Text::of).to_vec();
    let from = from.map(Text::of);
    let sent = run(state, view, Msg::LockWrite { names, from });
    let early = locks(&sent);
    let mut then = false;
    for change in sent.changes {
        assert!(!then, "the lock waits for every hash");
        let msg = answered(change, b"bytes");
        then = locks(&run(state, view, msg));
    }
    (early, then)
}

/// What the lock carries of the visit's write.
fn carried(state: &mut State) -> Option<WriteWait> {
    let mut into = Carried::empty();
    StickVisit::carry(state, &mut into);
    into.take::<WriteWait>(crate::WRITE_WAITING)
}

/// Invariant: Finish's Lock and write keeps the spend's results, by name and SHA-256, for the stick that is in, else for the one the PSBT came from, and only then asks the lock, in a clean process as in any other; with neither stick it keeps nothing and asks the lock all the same.
/// Regression: The lock began before the files were hashed, or a clean process kept nothing, so the next process had nothing to write.
/// Owner: app
#[test]
fn lock_and_write_keeps_the_results_for_the_spends_stick_and_then_asks_the_lock() {
    let cases = [
        (results(&["s"]), None, Some("id:s")),
        (results(&["s"]).with_unclean(), None, Some("id:s")),
        // The stick that is in is written, not the one the PSBT came from.
        (results(&["s"]), Some("id:t"), Some("id:s")),
        (results(&[]).with_unclean(), Some("id:t"), Some("id:t")),
    ];
    for (view, from, wanted) in cases {
        let mut state = State::new(None);
        let _ = facts(&mut state, &view);
        assert_eq!(pressed(&mut state, &view, from), (false, true));
        assert!(state.sheet.is_none(), "the lock's own sheet asks");
        let kept = carried(&mut state).expect("the write is kept");
        assert_eq!(kept.stick.as_deref(), wanted);
        assert!(kept.spend);
        assert_eq!(kept.names.len(), 2);
        assert_eq!(kept.hashes, vec![sha(b"bytes").0; 2]);
    }
    let view = results(&[]).with_unclean();
    let mut state = State::new(None);
    assert_eq!(pressed(&mut state, &view, None), (true, false));
    assert!(carried(&mut state).is_none());
}

/// Invariant: A write Finish's Lock and write keeps is given up when the sheet that asked for the lock goes with no lock, a hash still on its way included; a stick pulled or put in while that sheet stands does not give it up, as it may be for a stick that is out.
/// Regression: A cancelled Lock and write was written by a later lock, or the stick put in to take the files gave the write up.
/// Owner: app
#[test]
fn a_spends_write_goes_with_the_sheet_that_asked_for_its_lock() {
    let (none, s) = (results(&[]).with_unclean(), results(&["s"]).with_unclean());
    let mut state = State::new(None);
    let _ = facts(&mut state, &none);
    assert_eq!(pressed(&mut state, &none, Some("id:t")), (false, true));
    let _ = facts(&mut state, &s);
    let _ = facts(&mut state, &none);
    assert!(state.lock_to_write.is_some());
    let _ = run(&mut state, &none, Msg::NotLocked);
    assert!(carried(&mut state).is_none());

    let names = vec![Text::of("pay-final.txn")];
    let from = Some(Text::of("id:t"));
    let sent = run(&mut state, &none, Msg::LockWrite { names, from });
    let _ = run(&mut state, &none, Msg::NotLocked);
    for change in sent.changes {
        let msg = answered(change, b"bytes");
        assert!(!locks(&run(&mut state, &none, msg)));
    }
    assert!(carried(&mut state).is_none());
}

/// Which of Sign another, Lock and Power off the stick's card ends on.
fn end_card(state: &State, view: &TestView) -> [bool; 3] {
    let drawn = view.showing(|v, show| {
        let (_, card) = StickVisit::present(state, v, show).into_cards();
        faraday_app_test::hits_of((1400, 3000), |ui| {
            let _ = faraday_organisms::content::draw(&card, ui, (0.0, 0.0, 1400.0));
        })
    });
    let all = [Press::SignAnother, Press::Lock, Press::PowerOff];
    all.map(|p| drawn.iter().any(|h| h.press == p))
}

/// Invariant: Once the next process has written a spend's results to its stick and read them back, the stick's card, which its arrival brings up, ends on Sign another, Lock and Power off; a write that failed, and a take-away's write kept the same way, end on none of them, nor does what a write before the lock left said.
/// Regression: The page after Lock and write said nothing of what to do next, where main ended on Finish's card.
/// Owner: app
#[test]
fn the_page_after_a_spends_write_ends_on_finishs_card() {
    let end = |spend: bool, fails: bool| {
        let view = results(&["s"]);
        let wait = WriteWait {
            stick: Some(Text::of("id:s")),
            label: Text::default(),
            spend,
            names: vec![Text::of("pay-final.txn")],
            hashes: vec![sha(b"bytes").0],
        };
        let again = WriteWait::decode(wait.encode().expose()).expect("kept");
        let mut state = State::new(Some(again));
        let mut arrived = facts(&mut state, &view);
        let take = answered(arrived.changes.remove(0), b"bytes");
        let mut then = run(&mut state, &view, take);
        let ask = then.asks.remove(0);
        let wrote = if fails {
            let (_, reply) = faraday_app_test::asked(ask);
            let failed =
                faraday_port::storage::StorageAnswer::Written(Err(faraday_port::Failure::NoRoom));
            reply(faraday_port::Answer::Storage(failed)).0
        } else {
            super::write_answered(ask)
        };
        let _ = run(&mut state, &view, wrote);
        let ends = end_card(&state, &view);
        // The process after the next lock is on its way to an end card of its own: the receipt it
        // was given is of the write before that lock, and ends nothing.
        let mut into = Carried::empty();
        StickVisit::carry(&mut state, &mut into);
        let (mut next, _) = StickVisit::start(&mut into, &view.ctx());
        if !fails {
            assert!(next.last_write().is_some(), "the receipt crosses the lock");
        }
        next.signed_end = true;
        assert_eq!(end_card(&next, &view), [false; 3], "a receipt from before");
        ends
    };
    assert_eq!(end(true, false), [true; 3]);
    assert_eq!(end(true, true), [false; 3], "nothing was written");
    assert_eq!(end(false, false), [false; 3], "not a spend's write");
}
