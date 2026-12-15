//! Make a backup plan opens the board for good (`docs/BACKUP-FLOW.md` §19.3).

use faraday_app_test::TestView;
use faraday_kernel::StepFlow;
use faraday_strings::EN;

use super::quick_support::{begin, begun_quick, quick, show_seed, title};
use super::{drawn, held, on, press_drawn};
use crate::state::Stage;
use crate::{From, QuickPress};

/// Invariant: Make a backup plan on Make a copy opens the board on the plan as it stands, with Make the checklist at its foot, and a later Begin on the wallet opens the board again, not Make a copy.
/// Regression: The quick paper backup offered no way to the board, or Begin again put the person back on Make a copy after they chose to make a plan.
/// Owner: app
#[test]
fn make_a_backup_plan_opens_the_board_for_good() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    show_seed(&mut state, &cx);
    let _ = press_drawn(&mut state, &cx, false, quick(QuickPress::Plan));
    assert_eq!(state.inner().stage(), Stage::Plan);
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts.iter().any(|t| t == EN.plan_make_the_checklist),
        "{texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == super::quick_support::WORD),
        "the seed is put away"
    );
    let _ = begin(&mut state, &cx, From::Create);
    assert_eq!(state.inner().stage(), Stage::Plan);
    assert_ne!(title(&state), Some(EN.quick_write_title));
    assert_eq!(state.inner().at(), crate::Step::Plan);
}
