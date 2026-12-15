//! Check my copy's match completes the quick paper backup's checklist: the blank templates and
//! the envelopes are recorded with it (`docs/BACKUP-FLOW.md` §19.5, §19.7).

use faraday_app_test::TestView;
use faraday_strings::EN;

use super::quick_support::{begun_quick, typed_back, written};
use super::{Pressing, drawn, held, on, press_drawn};
use crate::{From, Out};

/// Invariant: The seed typed back on Check my copy marks the copy, the blank templates and the envelopes done, so every item is done at the match and Complete names Make a new wallet, once; Done then opens the end card.
/// Regression: The quick paper backup left its templates and envelopes to press on a checklist it does not show, so the backup never completed and the idle lock never came back.
/// Owner: app
#[test]
fn the_match_completes_the_checklist_and_is_told_once() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    written(&mut state, &cx);
    assert!(!state.inner().rows().iter().any(|r| r.done));
    let outs = typed_back(&mut state, &cx);
    assert!(state.inner().rows().iter().all(|r| r.done));
    let told = outs
        .iter()
        .filter(|o| matches!(o, Out::Complete(From::Create)))
        .count();
    assert_eq!(told, 1, "Complete is told once");
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.item_action_done), "{texts:?}");
    let fx = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert!(!fx.outs.iter().any(|o| matches!(o, Out::Complete(_))));
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.backup_done_open_wallet));
}
