//! A press on a kept old part the plan no longer keeps (`docs/BACKUP-FLOW.md` §17.26).

use faraday_app_test::TestView;

use super::old_support::{OLD_A, OLD_B, destroyed, split_again, still_kept};
use super::{held, on, press_bar, press_drawn};
use crate::Old;

/// Invariant: Still kept on a part the plan no longer keeps (a press from a frame drawn before) marks nothing.
/// Regression: The press marked the part whether or not the plan kept it.
/// Owner: app
#[test]
fn still_kept_on_a_part_no_longer_kept_marks_nothing() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    let mut state = split_again(&cx, &[[[7, 7, 7, 7], [8, 8, 8, 8]]]);
    let (a, b) = (Old::Part(0, OLD_A), Old::Part(0, OLD_B));
    let _ = press_drawn(&mut state, &cx, false, destroyed(a));
    let _ = press_bar(&mut state, &cx, still_kept(a));
    assert!(state.inner().old_answered().is_empty());
    let _ = press_drawn(&mut state, &cx, false, still_kept(b));
    assert_eq!(state.inner().old_answered(), [b]);
}
