//! Show the seed on Check my copy goes back to Make a copy (`docs/BACKUP-FLOW.md` §19.2).

use faraday_app_test::TestView;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::quick_support::{begun_quick, show_seed, title, written};
use super::{Pressing, drawn, held, on, press_drawn};
use crate::{From, Press};

/// Invariant: Check my copy draws Show the seed; its press wipes the check and Make a copy stands again with the seed behind the device check, and I wrote them down opens Check my copy again once it answered.
/// Regression: Check my copy had no way back to the seed but leaving the backup, so a person who wrote a word wrong could not look again.
/// Owner: app
#[test]
fn show_the_seed_on_check_my_copy_goes_back_to_make_a_copy() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    written(&mut state, &cx);
    assert!(
        state
            .inner()
            .copy()
            .check(crate::copy::Of::Words(0))
            .is_some()
    );
    show_seed(&mut state, &cx);
    assert_eq!(title(&state), Some(EN.quick_write_title));
    assert!(
        state
            .inner()
            .copy()
            .check(crate::copy::Of::Words(0))
            .is_none()
    );
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == super::quick_support::WORD));
    assert!(hits.contains(&FlowPress::Own(Press::CopyShow)));
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert_eq!(title(&state), Some(EN.quick_check_title));
}
