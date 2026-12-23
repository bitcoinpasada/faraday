//! Lock and write refused while a vault keeps the wallet's plan for the other key order: the
//! lock writes nothing over a plan the wallet does not read.

use faraday_kernel::shared::Changed;
use faraday_kernel::{Feature, Notice, vaults};

use super::handover::{at_the_sticks, sealed_description, with};
use super::{go_on, on, stopped};
use crate::tests_plan::{held_of, saved_answers, shelf, shelf_elsewhere, wallets};
use crate::{BackUp, Refusal};

/// Invariant: A vault opened after the checklist was made, keeping the wallet's plan for the other key order, refuses Lock and write, drawn and pressed, with every other item done, so no stick is written and no vault given a second plan.
/// Regression: The lock did not check the vaults for the swapped-key refusal, so a backup went on over a shares plan kept for the other key order (main 4911dc5c9).
/// Owner: app
#[test]
fn lock_and_write_is_refused_over_a_plan_of_the_other_key_order() {
    let (policy, other) = wallets();
    let held = held_of(&other);
    let first = with(shelf(&other, &sealed_description()));
    let mut state = at_the_sticks(&on(&first, &held));
    assert!(stopped(&state, &on(&first, &held)).is_none());
    let kept = shelf_elsewhere(&policy, &saved_answers(&policy, true));
    let opened = Changed::Vaults(vaults::Changed::Opened(kept.id()));
    let view = with(kept);
    let cx = on(&view, &held);
    let _ = <BackUp as Feature>::notice(&mut state, &Notice::Shared(&opened), &cx);
    assert!(matches!(stopped(&state, &cx), Some(Refusal::OtherKeyOrder)));
    assert!(go_on(&mut state, &cx).changes.is_empty());
}
