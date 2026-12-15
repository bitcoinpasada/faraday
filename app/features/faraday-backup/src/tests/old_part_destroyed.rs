//! I destroyed it on a kept old Seed XOR part, as Back up's paper section draws it
//! (`docs/BACKUP-FLOW.md` §17.26).

use faraday_app_test::TestView;
use faraday_plan::{At, Edit, What};

use super::old_support::{OLD_A, OLD_B, destroyed, part_row, places_of, route, split_again};
use super::{drawn, held, on, press_drawn};
use crate::tests_plan::saves;
use crate::{Old, Own};

/// Invariant: I destroyed it on a kept old part takes it off the plan wherever it is kept, and the save that follows carries its drop so its notes go with it, even when the press came while the checklist's first save had not been answered.
/// Regression: A change while the first save waited was counted as saved by that save's answer and never sent, so the part's notes stayed in the vault's record (main 8a9450198).
/// Owner: app
#[test]
fn a_destroyed_old_part_leaves_the_plan_and_its_notes_go_with_the_next_save() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    let mut state = split_again(&cx, &[[[7, 7, 7, 7], [8, 8, 8, 8]]]);
    let a = Old::Part(0, OLD_A);
    let at = places_of(&state, a);
    assert_eq!(at.len(), 1);
    assert!(drawn(&state, &cx, false).0.contains(&part_row(1, at[0])));
    // The checklist's first save is still out: nothing more goes yet.
    let fx = press_drawn(&mut state, &cx, false, destroyed(a));
    assert!(saves(fx.changes).is_empty());
    assert!(places_of(&state, a).is_empty());
    assert_eq!(places_of(&state, Old::Part(0, OLD_B)).len(), 1);
    assert!(!drawn(&state, &cx, false).0.contains(&part_row(1, at[0])));
    // Its answer comes: the change goes after it, with the part's drop.
    let sent = saves(route(&mut state, &cx, Own::PlanSaved(Ok(()))).changes);
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0]
            .edits
            .contains(&Edit::Drop(At::Place(at[0]), What::XorKept(0, OLD_A)))
    );
    assert!(
        crate::old::kept(&sent[0].answers)
            .iter()
            .all(|(o, _)| *o != a)
    );
}
