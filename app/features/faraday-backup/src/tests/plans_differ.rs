//! Lock and write waits while the open vaults keep copies of the wallet's plan that differ: the
//! plan is kept in each vault that keeps it, and no stick is written from one copy while another
//! says otherwise.

use faraday_app_test::TestView;

use crate::Refusal;
use crate::tests::on;
use crate::tests_plan::{held_of, saved_answers, shelf_twice, wallets};

/// Invariant: With two copies of the wallet's plan that differ, Lock and write is refused with "The open vaults keep different copies of this plan" ahead of the items left; with two copies alike it waits only for the other items.
/// Regression: The sticks were written from the first copy read while another vault kept a different plan, so the backup on the sticks and the plan in a vault disagreed.
/// Owner: app
#[test]
fn lock_and_write_is_refused_while_the_copies_of_the_plan_differ() {
    let (policy, _) = wallets();
    let held = held_of(&policy);
    let split = saved_answers(&policy, true);
    let whole = saved_answers(&policy, false);
    for (b, differ) in [(&split, true), (&whole, false)] {
        let view = TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(shelf_twice(&policy, &whole, b)));
        let cx = on(&view, &held);
        let flow = crate::tests::checklist(&cx);
        // Write to sticks waits behind the wallet's sheets, which nothing marks done yet, so the
        // press cannot be reached here: the gate both its drawn Continue and its press ask is.
        let gate = flow.lock_refusal();
        if differ {
            assert!(matches!(gate, Some(Refusal::PlansDiffer)));
        } else {
            assert!(matches!(gate, Some(Refusal::ItemsLeft)));
        }
    }
}
