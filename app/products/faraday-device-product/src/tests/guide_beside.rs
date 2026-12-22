//! Guide beside the page, as a person meets it on the device app: the ? on the top app bar opens
//! it as the pane at the window's right edge where the window holds it, as the strip at the
//! window's foot where the window is wide but too narrow for the pane, and the page keeps the
//! room it has left of the pane.

use faraday_guide_sheet::Press as G;
use faraday_organisms::Pressed;
use faraday_port::Adapters;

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
    run.after_the_slide();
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
    run.after_the_slide();
    assert!(run.draws_where(guide(closes)));
    run.touch_where(guide(opens));
    run.after_the_slide();
    assert!(!run.draws_where(guide(closes)), "the second ? puts it away");
}

/// Invariant: On a window with the wide layout too narrow for the pane the ? opens the strip at the foot, which opens the whole guide over the page, and Done goes back to the strip, whose close button puts the guide away.
/// Regression: The guide opened as a sheet that nothing brings back, no strip drawn, or the strip left standing after its close.
/// Owner: app
#[test]
fn a_narrow_wide_window_holds_the_guide_as_a_strip_that_opens_the_sheet() {
    let mut run = Run::start_at(1366, 768, 160);
    run.touch_where(guide(opens));
    run.after_the_slide();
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

/// The window made `width` by `height` at `dpi`, as a person resizes it.
fn resize(run: &mut Run, width: u16, height: u16, dpi: u16) {
    let display = faraday_port::values::Display {
        width,
        height,
        dpi,
        orientation: faraday_port::values::Orientation::Landscape,
        rotation_offered: None,
        external: false,
        preview: None,
    };
    for effect in run
        .runtime
        .event(faraday_port::event::Event::Display(display))
    {
        run.fixtures.carry(effect);
    }
    run.settle();
    run.after_the_slide();
}

fn focuses(p: &G) -> bool {
    matches!(p, G::Focus)
}

fn contents(p: &G) -> bool {
    matches!(p, G::Contents)
}

/// Invariant: An open guide follows the window across the width that holds the pane: the pane open on a wide window becomes the strip when the window is made narrower and the pane again when it is made wide, on the same page, with no press.
/// Regression: Nothing sent the guide a follow, so a window resized across the width kept the form the guide opened in (a pane squeezed into a window that cannot hold it, or a strip left where the pane fits).
/// Owner: app
#[test]
fn a_resized_window_turns_the_open_guide_into_the_strip_and_back() {
    let mut run = Run::start_at(1920, 1080, 160);
    run.touch_where(guide(opens));
    run.after_the_slide();
    assert!(run.draws_where(guide(closes)), "the pane at 1920 wide");
    resize(&mut run, 1366, 768, 160);
    assert!(run.draws_where(guide(expands)), "the strip at 1366 wide");
    assert!(!run.draws_where(guide(closes)), "no pane in it");
    resize(&mut run, 1920, 1080, 160);
    assert!(run.draws_where(guide(closes)), "the pane again");
    assert!(!run.draws_where(guide(expands)), "no strip beside it");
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

/// Invariant: On the small panel the guide stays the sheet and no follow turns it into a pane or a strip.
/// Regression: A follow that read the window as extra-large on the small panel and put the pane over the Pi's Home.
/// Owner: app
#[test]
fn the_small_panel_keeps_the_guide_a_sheet() {
    let mut run = Run::start();
    run.touch_where(homes_guide_row);
    assert_eq!(run.sheets(), 1, "the sheet");
    assert!(!run.draws_where(guide(expands)), "no strip");
    resize(&mut run, 240, 320, 286);
    assert_eq!(run.sheets(), 1, "still the sheet on the smaller panel");
    assert!(!run.draws_where(guide(expands)), "no strip there either");
}

/// Invariant: Guide opened from the Pi's Home row stands as the pane at once where the window then holds one, the sheet never standing over the page after the update that made the window wide.
/// Regression: The row opened with a room that is not extra-large and nothing followed it, so the sheet stood over the wide Home.
/// Owner: app
#[test]
fn homes_guide_row_becomes_the_pane_when_the_window_holds_one() {
    let mut run = Run::start();
    run.touch_where(homes_guide_row);
    assert_eq!(run.sheets(), 1, "the sheet on the small panel");
    resize(&mut run, 1920, 1080, 160);
    assert_eq!(run.sheets(), 0, "no sheet over the page");
    assert!(run.draws_where(guide(closes)), "the pane's close button");
}

/// Invariant: An open guide moves with the page: the flow Make a new wallet opens its own guide page (through its step's section), as the ? names it, not the page of the destination it was open at.
/// Regression: The guide stayed at the page it opened at while the flow went on, or the step's key was not the flow's.
/// Owner: app
#[test]
fn a_page_change_moves_the_open_guide_to_the_flows_own_page() {
    let mut run = Run::start_at(1920, 700, 160);
    run.watch_text();
    run.touch_where(guide(opens));
    run.after_the_slide();
    run.rest();
    let create_page = |run: &Run| {
        run.texts()
            .iter()
            .any(|t| t.contains("Make a new wallet is one card per step"))
    };
    assert!(!create_page(&run), "Home's guide page first");
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    assert!(run.draws_where(guide(closes)), "the pane stays open");
    // The pane follows to the step's own section, below the page's lead: read back up to it.
    for _ in 0..60 {
        if create_page(&run) {
            break;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 1600, y: 350 },
            dx: 0,
            dy: -40,
        });
        run.rest();
    }
    assert!(create_page(&run), "the guide shows the flow's own page");
}

/// Invariant: With the pane open, typing into Find goes to Find once it is pressed, and Escape leaves Find, then clears what is typed, then puts the pane away.
/// Regression: The root sent the guide no keys, so Find took no typing beside a page and Escape went back a page instead of putting the pane away.
/// Owner: app
#[test]
fn find_takes_typing_beside_the_page_and_escape_leaves_clears_then_closes() {
    use faraday_port::event::{Input, Key};
    let mut run = Run::start_at(1920, 1080, 160);
    run.watch_text();
    run.touch_where(guide(opens));
    run.after_the_slide();
    run.touch_where(guide(contents));
    run.touch_where(guide(focuses));
    run.typed("zqx");
    run.rest();
    assert!(
        run.texts().iter().any(|t| t.contains("zqx")),
        "Find holds the typing"
    );
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t.contains("zqx")),
        "the first Escape leaves the field"
    );
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(
        run.draws_where(guide(closes)),
        "the second Escape clears Find only"
    );
    assert!(
        !run.texts().iter().any(|t| t.contains("zqx")),
        "Find is empty"
    );
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(
        !run.draws_where(guide(closes)),
        "the third Escape puts the pane away"
    );
}
