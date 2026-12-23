//! Back up begun again on a wallet whose backup flow is past its lock: the flow's marks come back
//! (`Own::MarksKept`), so what was done before Lock and write stays done (`docs/BACKUP-FLOW.md`
//! §10.2, §15.8).

use faraday_app_test::TestView;
use faraday_kernel::{Carried, Feature, StepFlow, WalletId};
use faraday_plan::Item;

use super::{Run, begun_run, checklist_run, go_on, held, is_done, on, stopped, tell};
use crate::{BackUp, From, Out, Own, Refusal, Returned, Step};

/// Invariant: Back up begun on a wallet says so with the wallet's checksum, for its backup flow to answer; the marks the flow carried across its lock leave their items done and the backup past its lock, and marks for another wallet change nothing.
/// Regression: Own::PastLock was never sent and the carried marks were read by no one, so after the lock Back up asked again for every item done before Lock and write, and let paper already made be moved.
/// Owner: app
#[test]
fn the_marks_the_flow_carried_leave_their_items_done() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let id = WalletId::minted(0);
    let begin = Own::Begin {
        wallet: id,
        from: From::Wallet,
    };
    let (mut fresh, _) = <BackUp as Feature>::start(&mut Carried::empty(), &cx);
    let outs = tell(&mut fresh, &cx, begin).outs;
    let sum = held.wallets_ref()[0].policy.checksum();
    let says = |o: &Out| matches!(o, Out::Begun { wallet, checksum, .. } if *wallet == id && checksum.as_str() == sum);
    assert!(outs.iter().any(says));

    let mut state = checklist_run(&cx);
    let marks = |wallet, printed| Own::MarksKept {
        wallet: WalletId::minted(wallet),
        marks: Box::new(Returned {
            printed,
            ..Returned::default()
        }),
    };
    // Those of another wallet do nothing, and what is marked stays: marks carried with nothing
    // done take nothing back.
    for (kept, done) in [
        (marks(1, true), false),
        (marks(0, true), true),
        (marks(0, false), true),
    ] {
        let _ = tell(&mut state, &cx, kept);
        assert_eq!(is_done(&state, Item::Templates), done);
        assert_eq!(state.inner().past_lock(), done);
    }
}

/// Invariant: Past its lock a backup makes no checklist and takes no Lock and write, whatever its board was changed to, and nothing is asked of the vaults.
/// Regression: Make the checklist was taken there and saved the changed plan into every open vault.
/// Owner: app
#[test]
fn past_its_lock_a_backup_makes_no_checklist_and_no_lock() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let past = |state: &mut Run| {
        let marks = Box::new(Returned::default());
        let wallet = WalletId::minted(0);
        let _ = tell(state, &cx, Own::MarksKept { wallet, marks });
    };
    let mut state = begun_run(&cx);
    past(&mut state);
    assert!(matches!(stopped(&state, &cx), Some(Refusal::PastLock)));
    assert!(go_on(&mut state, &cx).changes.is_empty());
    assert!(tell(&mut state, &cx, Own::Checklist).changes.is_empty());
    assert_eq!(state.inner().at(), Step::Plan);
    // One whose checklist stood when the flow answered.
    let mut state = checklist_run(&cx);
    let _ = tell(&mut state, &cx, Own::PlanSaved(Ok(())));
    past(&mut state);
    let why = state.inner().lock_refusal(&cx.view);
    assert!(matches!(why, Some(Refusal::PastLock)));
}
