//! A press on a kept old part the plan no longer keeps (`docs/BACKUP-FLOW.md` §17.26).

use faraday_app_test::TestView;

use super::old_support::{OLD_A, destroyed, route, split_again};
use super::{held, on, press_drawn};
use crate::{Old, Own};

/// Invariant: I destroyed it or Still kept on a part the plan no longer keeps (a press from a frame drawn before) changes nothing: the plan, its edits and the parts still kept stay as they were.
/// Regression: The section's presses named a part by its place in the list, so a second press from the same frame took off the part that had moved into that place.
/// Owner: app
#[test]
fn a_press_on_a_part_no_longer_kept_changes_nothing() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    let mut state = split_again(&cx, &[[[7, 7, 7, 7], [8, 8, 8, 8]]]);
    let a = Old::Part(0, OLD_A);
    let _ = press_drawn(&mut state, &cx, false, destroyed(a));
    let answers = state.inner().answers().clone();
    let edits = state.inner().edits().to_vec();
    // The same press again, and Still kept, from the frame before.
    let _ = route(&mut state, &cx, Own::OldDestroyed(a));
    let _ = route(&mut state, &cx, Own::OldKept(a));
    assert_eq!(*state.inner().answers(), answers);
    assert_eq!(state.inner().edits(), edits.as_slice());
    assert!(state.inner().old_answered().is_empty());
}
