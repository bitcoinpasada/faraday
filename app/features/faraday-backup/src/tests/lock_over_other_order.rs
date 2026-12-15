//! Lock and write refused while a vault keeps the wallet's plan for the other key order: the
//! lock writes nothing over a plan the wallet does not read.

use faraday_app_test::TestView;
use faraday_kernel::shared::Changed;
use faraday_kernel::{Notice, StepFlow, vaults};
use faraday_plan::Item;

use crate::tests::{checklist, on};
use crate::tests_plan::{held_of, saved_answers, shelf, wallets};
use crate::{Own, Refusal};

/// Invariant: A vault opened after the checklist was made, keeping the wallet's plan for the other key order, refuses Lock and write at the press, so no stick is written and no vault given a second plan.
/// Regression: The lock did not check the vaults for the swapped-key refusal, so a backup went on over a shares plan kept for the other key order (main 4911dc5c9).
/// Owner: app
#[test]
fn lock_and_write_is_refused_over_a_plan_of_the_other_key_order() {
    let (policy, other) = wallets();
    let saved = saved_answers(&policy, true);
    let held = held_of(&other);
    let first = TestView::device().with_selftest_passed();
    let mut flow = checklist(&on(&first, &held));
    let kept = shelf(&policy, &saved);
    let id = kept.id();
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(kept));
    let cx = on(&view, &held);
    drop(flow.notice(
        &Notice::Shared(&Changed::Vaults(vaults::Changed::Opened(id))),
        &cx,
    ));
    drop(flow.own(Own::Open(Item::Sticks), &cx));
    assert!(matches!(flow.forward(&cx), Err(Refusal::OtherKeyOrder)));
}
