//! Still kept on a kept old Seed XOR part, in Back up's paper section
//! (`docs/BACKUP-FLOW.md` §17.26).

use faraday_app_test::TestView;
use faraday_strings::EN;

use super::old_support::{OLD_A, destroyed, places_of, split_again, still_kept};
use super::{drawn, held, on, press_drawn};
use crate::Old;

/// Invariant: Still kept leaves the plan as it was and the part where it is: its row reads Still kept and offers I destroyed it alone.
/// Regression: Still kept took the part off the plan as I destroyed it does, so a part still on paper was no longer counted for a place lost.
/// Owner: app
#[test]
fn still_kept_leaves_the_part_on_the_plan_and_says_so() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    let mut state = split_again(&cx, &[[[7, 7, 7, 7], [8, 8, 8, 8]]]);
    let a = Old::Part(0, OLD_A);
    let before = state.inner().answers().clone();
    let _ = press_drawn(&mut state, &cx, false, still_kept(a));
    assert_eq!(*state.inner().answers(), before);
    assert_eq!(places_of(&state, a).len(), 1);
    let (texts, presses) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.paper_old_kept));
    assert!(!presses.contains(&still_kept(a)));
    assert!(presses.contains(&destroyed(a)));
}
