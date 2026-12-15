//! With Motion On the guide's pane beside the panes and a bottom sheet (the guide's sheet on the
//! small panel) slide in over 600 ms, and under Off they stand where they end at once (F352
//! point 3).

use faraday_guide_sheet::Press as G;

use super::motion_setting::kit_with;
use super::{AppPress, Press, Run};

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

/// The Pi's Home guide row, as the small panel draws it.
fn homes_guide_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Guide
        )))
    )
}

/// Where the guide's close button is drawn, `(x, y)` of its hit: it stands in the pane, or in
/// the sheet's foot (the zones beside the sheet, which also close it, are wider), so it moves
/// with whichever slides. None while it is wholly off the window,
/// where nothing of it takes a press.
fn close_at(run: &Run) -> Option<(i32, i32)> {
    run.runtime
        .hits()
        .iter()
        .find(|h| guide(closes)(&h.press) && h.rect.w < 200 && h.rect.h >= 40)
        .map(|hit| (hit.rect.x, hit.rect.y))
}

/// What a person sees as the guide opens: where its close button stood and whether a slide was
/// still running, in the first frame, 300 ms in and 700 ms in.
type Looks = [(Option<(i32, i32)>, bool); 3];

/// Opens the guide with `open` and looks at the first frame, 300 ms in and 700 ms in.
fn opened(run: &mut Run, open: &dyn Fn(&mut Run)) -> Looks {
    run.rest();
    open(run);
    let mut seen = [(None, false); 3];
    for (i, advance) in [0, 300, 400].into_iter().enumerate() {
        if advance > 0 {
            run.fixtures.advance(advance);
            run.settle();
        }
        seen[i] = (close_at(run), run.runtime.seen().sliding);
    }
    seen
}

/// Invariant: With Motion On the guide's pane comes in from the window's right edge over 600 ms: nothing of it is on the window in the first frame, its close button stands further right 300 ms in than at rest, and the frames go on until the slide is over; under Off the first frame is the one at rest.
/// Regression: The guide's pane drawn at its place in its first frame (the slide never built, `Ui` having no frame time), or Off sliding too.
/// Owner: app
#[test]
fn the_guide_pane_slides_in_beside_the_panes_and_stands_at_once_under_off() {
    let open = |run: &mut Run| run.touch_where(guide(opens));
    let mut run = Run::start_at(1920, 1080, 160);
    let [first, mid, end] = opened(&mut run, &open);
    let (mid_x, end_x) = (mid.0.expect("part way in").0, end.0.expect("in").0);
    assert!(first.0.is_none(), "off the window at the first frame");
    assert!(mid_x > end_x, "part way at 300 ms: {mid_x} against {end_x}");
    assert!(mid_x < 1920, "on the window by then");
    assert!(
        first.1 && mid.1 && !end.1,
        "frames asked until the slide is over"
    );

    let kit = kit_with("slides-pane-off", "motion=off\n");
    let mut run = Run::start_kit(&kit.0, 1920, 1080, 160);
    let [first, mid, end] = opened(&mut run, &open);
    assert!(end.0.is_some(), "the pane stands");
    assert_eq!(first, end, "at once under Off");
    assert_eq!(mid, end);
    assert!(!first.1, "no frame asked");
}

/// Invariant: With Motion On a bottom sheet (the guide's sheet on the small panel) comes up from the window's foot over 600 ms: its close button stands lower in the first frame, lower 300 ms in than at rest, and the frames go on until the slide is over; under Off the first frame is the one at rest.
/// Regression: A bottom sheet drawn at its place in its first frame, or sliding under Off.
/// Owner: app
#[test]
fn a_bottom_sheet_slides_up_on_the_small_panel_and_stands_at_once_under_off() {
    let open = |run: &mut Run| run.touch_where(homes_guide_row);
    let mut run = Run::start();
    let [first, mid, end] = opened(&mut run, &open);
    assert_eq!(run.sheets(), 1, "the sheet");
    let high = i32::from(run.size.1);
    let (mid_y, end_y) = (mid.0.expect("part way up").1, end.0.expect("up").1);
    assert!(
        first.0.is_none_or(|(_, y)| y > mid_y),
        "below where it is 300 ms in: {first:?}"
    );
    assert!(
        mid_y > end_y && mid_y < high,
        "part way at 300 ms: {mid_y} against {end_y}"
    );
    assert!(
        first.1 && mid.1 && !end.1,
        "frames asked until the slide is over"
    );

    let kit = kit_with("slides-sheet-off", "motion=off\n");
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    let [first, mid, end] = opened(&mut run, &open);
    assert!(end.0.is_some(), "the sheet stands");
    assert_eq!(first.0, end.0, "at once under Off");
    assert_eq!(mid.0, end.0);
    assert!(!first.1, "no frame asked");
}

/// Invariant: Once the bottom sheet has slid in its Close is where it stands at rest and takes the press, and the sheet is put away.
/// Regression: The sheet's controls left at the place it slid from, or unpressable once it had slid.
/// Owner: app
#[test]
fn the_sheet_takes_a_press_at_rest_after_it_slid() {
    let mut run = Run::start();
    run.rest();
    run.touch_where(homes_guide_row);
    assert_eq!(run.sheets(), 1, "the sheet");
    run.touch_where(guide(closes));
    assert_eq!(run.sheets(), 0, "Close puts it away");
}
