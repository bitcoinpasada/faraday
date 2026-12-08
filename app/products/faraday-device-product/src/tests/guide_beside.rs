//! Guide beside the page, as a person meets it on the device app: the ? on the top app bar opens
//! it as the pane at the window's right edge where the window holds it, as the strip at the
//! window's foot where the window is wide but too narrow for the pane, and the page keeps the
//! room it has left of the pane.

use faraday_guide_sheet::Press as G;
use faraday_organisms::Pressed;

use super::Run;
use crate::{AppPress, Press};

/// The press the app makes of one of Guide's.
fn guide(is: impl Fn(&G) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Guide(g))) if is(g)
        )
    }
}

fn opens(p: &G) -> bool {
    matches!(p, G::Open(_))
}

fn closes(p: &G) -> bool {
    matches!(p, G::Close)
}

fn expands(p: &G) -> bool {
    matches!(p, G::Expand)
}

fn dismisses(p: &G) -> bool {
    matches!(p, G::Dismiss)
}

/// The left edge of the pane's box, from where its close button is drawn: the button stands
/// `GAP` inside the pane's right edge, which is `SUPPORT_PANE` from the pane's left.
fn pane_left(run: &Run) -> i32 {
    let hit = run
        .runtime
        .hits()
        .iter()
        .find(|h| guide(closes)(&h.press))
        .expect("the pane's close button is drawn");
    hit.rect.x + hit.rect.w + 8 - 400
}

/// Invariant: On a window that holds the pane, the ? on the top app bar opens Guide as the pane with its close button, nothing of the page is drawn under it, and the close button puts it away.
/// Regression: The pane never drawn (the ? opened a sheet nothing showed), the page's controls left under the pane, or the close button doing nothing.
/// Owner: app
#[test]
fn the_question_mark_opens_the_pane_beside_the_page_and_its_close_puts_it_away() {
    let mut run = Run::start_at(1920, 1080, 160);
    assert!(!run.draws_where(guide(closes)), "closed before the ?");
    run.touch_where(guide(opens));
    assert!(run.draws_where(guide(closes)), "the pane's close button");
    assert!(!run.draws_where(guide(expands)), "no strip beside the pane");
    let left = pane_left(&run);
    for hit in run.runtime.hits() {
        if guide(|_| true)(&hit.press) || hit.rect.y < 120 {
            continue;
        }
        assert!(
            hit.rect.x + hit.rect.w <= left || hit.rect.x >= left + 400,
            "a control of the page is under the pane: {:?}",
            hit.press.kind()
        );
    }
    run.touch_where(guide(closes));
    assert!(!run.draws_where(guide(closes)), "the pane is away");
    assert!(run.draws_where(guide(opens)), "the ? is still on the bar");
}

/// Invariant: The ? on the bar puts a shown pane away.
/// Regression: The ? opening a second guide over the pane instead of putting it away.
/// Owner: app
#[test]
fn the_question_mark_puts_the_pane_away() {
    let mut run = Run::start_at(1920, 1080, 160);
    run.touch_where(guide(opens));
    assert!(run.draws_where(guide(closes)));
    run.touch_where(guide(opens));
    assert!(!run.draws_where(guide(closes)), "the second ? puts it away");
}

/// Invariant: On a window with the wide layout too narrow for the pane the ? opens the strip at the foot, which opens the whole guide over the page, and Done goes back to the strip, whose close button puts the guide away.
/// Regression: The guide opened as a sheet that nothing brings back, no strip drawn, or the strip left standing after its close.
/// Owner: app
#[test]
fn a_narrow_wide_window_holds_the_guide_as_a_strip_that_opens_the_sheet() {
    let mut run = Run::start_at(1366, 768, 160);
    run.touch_where(guide(opens));
    assert!(run.draws_where(guide(expands)), "the strip stands");
    assert!(run.draws_where(guide(dismisses)), "with its close button");
    assert!(!run.draws_where(guide(closes)), "no pane, no sheet yet");
    run.touch_where(guide(expands));
    assert!(run.draws_where(guide(closes)), "the sheet's Done");
    run.touch_where(guide(closes));
    assert!(run.draws_where(guide(expands)), "back to the strip");
    run.touch_where(guide(dismisses));
    assert!(!run.draws_where(guide(expands)), "the strip is away");
    assert!(!run.draws_where(guide(dismisses)));
}
