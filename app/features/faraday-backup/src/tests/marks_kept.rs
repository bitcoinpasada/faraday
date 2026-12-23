//! Back up begun again on a wallet whose backup flow is past its lock: the flow's marks come back
//! (`Own::MarksKept`), so what was done before Lock and write stays done (`docs/BACKUP-FLOW.md`
//! §10.2, §15.8).

use faraday_app_test::{TestView, seen};
use faraday_kernel::{StepFlow, WalletId};
use faraday_plan::Item;

use crate::tests::{begun, checklist, held, on};
use crate::{BackUp, Out, Own, Refusal, Returned, Step};

fn done(flow: &BackUp, item: Item) -> bool {
    flow.rows().iter().any(|r| r.item == item && r.done)
}

/// Invariant: Back up begun on a wallet says so with the wallet's checksum, for its backup flow to answer; the marks the flow carried across its lock leave their items done and the backup past its lock, and marks for another wallet change nothing.
/// Regression: Own::PastLock was never sent and the carried marks were read by no one, so after the lock Back up asked again for every item done before Lock and write, and let paper already made be moved.
/// Owner: app
#[test]
fn the_marks_the_flow_carried_leave_their_items_done() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut fresh, _) = <BackUp as StepFlow>::start(&mut faraday_kernel::Carried::empty(), &cx);
    let outs = seen(fresh.own(
        Own::Begin {
            wallet: WalletId::minted(0),
            from: crate::From::Wallet,
        },
        &cx,
    ))
    .outs;
    let checksum = cx
        .view
        .session
        .wallet(WalletId::minted(0))
        .map(|w| w.policy.checksum().to_owned());
    assert!(outs.iter().any(|o| matches!(
        o,
        Out::Begun { wallet, checksum: c, .. }
            if *wallet == WalletId::minted(0) && Some(c.as_str()) == checksum.as_deref()
    )));
    let mut flow = checklist(&cx);
    let marks = |printed| Returned {
        printed,
        envelopes: printed,
        ..Returned::default()
    };
    assert!(!done(&flow, Item::Templates) && !flow.past_lock());
    let _ = seen(flow.own(
        Own::MarksKept {
            wallet: WalletId::minted(1),
            marks: Box::new(marks(true)),
        },
        &cx,
    ));
    assert!(!done(&flow, Item::Templates) && !flow.past_lock());
    let _ = seen(flow.own(
        Own::MarksKept {
            wallet: WalletId::minted(0),
            marks: Box::new(marks(true)),
        },
        &cx,
    ));
    assert!(done(&flow, Item::Templates) && flow.past_lock());
    // What was marked since stays marked: marks carried with nothing done take nothing back.
    let _ = seen(flow.own(
        Own::MarksKept {
            wallet: WalletId::minted(0),
            marks: Box::new(marks(false)),
        },
        &cx,
    ));
    assert!(done(&flow, Item::Templates));
}

/// Invariant: Past its lock a backup makes no checklist and takes no Lock and write, whatever its board was changed to, and nothing is asked of the vaults.
/// Regression: Make the checklist was taken there and saved the changed plan into every open vault.
/// Owner: app
#[test]
fn past_its_lock_a_backup_makes_no_checklist_and_no_lock() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let past = |flow: &mut BackUp| {
        let marks = Box::new(Returned::default());
        let wallet = WalletId::minted(0);
        let _ = seen(flow.own(Own::MarksKept { wallet, marks }, &cx));
    };
    let mut flow = begun(&cx);
    past(&mut flow);
    assert!(matches!(flow.forward(&cx), Err(Refusal::PastLock)));
    assert!(seen(flow.own(Own::Checklist, &cx)).changes.is_empty());
    assert_eq!(flow.at(), Step::Plan);
    // One whose checklist stood when the flow answered.
    let mut flow = checklist(&cx);
    let _ = seen(flow.own(Own::PlanSaved(Ok(())), &cx));
    past(&mut flow);
    assert!(matches!(flow.lock_refusal(), Some(Refusal::PastLock)));
    assert!(seen(flow.plan_fx(&cx)).changes.is_empty());
}
