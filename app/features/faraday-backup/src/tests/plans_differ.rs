//! Lock and write waits while the open vaults keep copies of the wallet's plan that differ: the
//! plan is kept in each vault that keeps it, and no stick is written from one copy while another
//! says otherwise.

use faraday_app_test::TestView;
use faraday_plan::text::{SealLine, with_seals};

use crate::Refusal;
use crate::tests::on;
use crate::tests_plan::{held_of, saved_answers, shelf_twice, wallets};

/// Invariant: With two copies of the wallet's plan that differ, Lock and write is refused with "The open vaults keep different copies of this plan" ahead of the items left; with two copies alike it waits only for the other items, whatever each says of the other vaults' seals and of the keys that wait.
/// Regression: The sticks were written from the first copy read while another vault kept a different plan, so the backup on the sticks and the plan in a vault disagreed; then the copies were compared with the other vault's seal count each records, so no plan kept in two vaults could be locked and written.
/// Owner: app
#[test]
fn lock_and_write_is_refused_while_the_copies_of_the_plan_differ() {
    let (policy, _) = wallets();
    let held = held_of(&policy);
    let split = saved_answers(&policy, true);
    let whole = saved_answers(&policy, false);
    let (split, whole_text) = (split.to_text(), whole.to_text());
    let seal = SealLine {
        id: [b'7'; 32],
        count: 2,
        digest: [0x42; 32],
    };
    let mut own_lines = with_seals(&whole_text, &[seal]);
    own_lines.push_str("held 73c5da0a\n");
    let copies = [(&*split, true), (&*whole_text, false), (&*own_lines, false)];
    for (b, differ) in copies {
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
