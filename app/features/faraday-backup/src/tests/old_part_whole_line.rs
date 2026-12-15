//! The line that the kept old parts rebuild the key, in Back up's paper section
//! (`docs/BACKUP-FLOW.md` §17.26).

use faraday_app_test::TestView;
use faraday_strings::EN;

use super::old_support::{OLD_A, destroyed, split_again};
use super::{drawn, held, on, press_drawn};
use crate::Old;

/// Invariant: "Every old part is still kept" stands only while every part of one old set is kept; parts of two old sets never make a whole one together.
/// Regression: The kept parts were counted against a set's size whatever set they came from, so one part of each of two old sets read as rebuilding the key (main 30b7a51f1).
/// Owner: app
#[test]
fn the_old_parts_rebuild_the_key_only_while_one_old_set_is_whole() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    let second = [[7, 7, 7, 7], [8, 8, 8, 8]];
    let mut state = split_again(&cx, &[second, [[5, 5, 5, 5], [6, 6, 6, 6]]]);
    let whole = |state: &super::Run| {
        drawn(state, &cx, false)
            .0
            .iter()
            .any(|t| t == EN.paper_old_whole)
    };
    assert!(whole(&state));
    // One part of the first old set destroyed: the second old set is still whole.
    let _ = press_drawn(&mut state, &cx, false, destroyed(Old::Part(0, OLD_A)));
    assert!(whole(&state));
    // One part of the second too: two parts are kept, one of each set, and neither set is whole.
    let _ = press_drawn(&mut state, &cx, false, destroyed(Old::Part(0, second[1])));
    assert_eq!(crate::old::kept(state.inner().answers()).len(), 2);
    assert!(!whole(&state));
}
