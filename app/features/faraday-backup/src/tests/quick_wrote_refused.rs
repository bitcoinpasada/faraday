//! Make a copy's I wrote them down goes on only once the seed was shown (`docs/BACKUP-FLOW.md`
//! §19.2).

use faraday_app_test::TestView;
use faraday_strings::EN;

use super::quick_support::{begun_quick, show_seed, title};
use super::{Pressing, drawn, held, on, press_drawn};
use crate::From;

/// Invariant: On Make a copy, I wrote them down before the seed was shown is refused with its reason and Check my copy does not open; once Show the seed's device check answered, the same press opens Check my copy.
/// Regression: I wrote them down went on with the seed never shown, so Check my copy asked for words the person had no way to have written.
/// Owner: app
#[test]
fn i_wrote_them_down_waits_for_the_seed_shown() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    let (before, _) = drawn(&state, &cx, false);
    assert!(!before.iter().any(|t| t == EN.quick_show_first));
    let fx = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert!(fx.outs.is_empty());
    assert_eq!(title(&state), Some(EN.quick_write_title));
    let (after, _) = drawn(&state, &cx, false);
    assert!(after.iter().any(|t| t == EN.quick_show_first), "{after:?}");
    show_seed(&mut state, &cx);
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert_eq!(title(&state), Some(EN.quick_check_title));
}
