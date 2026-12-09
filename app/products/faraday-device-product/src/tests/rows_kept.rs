//! A page's rows are kept for a scroll step to move only where the page scrolls (04 K16): a page
//! whose content fits its view keeps no copy of them, so a frame of it at a desktop size costs no
//! copy of the screen's pixels, and a page that scrolls still keeps them (`docs/DRAW-COST.md` §3).

use super::Run;

/// The images the runtime keeps of the page shown: its regions' rows.
fn kept_of_page(run: &Run) -> usize {
    let seen = run.runtime.seen();
    seen.kept.iter().filter(|k| k.id.0 == seen.page).count()
}

/// Invariant: Home on a desktop-sized display, where its content fits the view, keeps no copy of its rows between frames; on the Pi's panel, where Home scrolls, it keeps them for a scroll step.
/// Regression: Every frame copied each moving region's visible rows out of the frame and wiped the copy at the next, a whole screen's pixels twice a frame at 3840x2160 on a page that could not scroll.
/// Owner: app
#[test]
fn a_page_that_fits_keeps_no_rows() {
    let mut run = Run::start_at(1920, 1080, 160);
    run.rest();
    assert_eq!(run.page().0, "home.Home", "Home is shown");
    assert_eq!(kept_of_page(&run), 0, "Home fits: no rows kept");

    let mut run = Run::start_at(480, 640, 286);
    run.rest();
    assert_eq!(run.page().0, "home.Home", "Home is shown");
    assert_eq!(
        kept_of_page(&run),
        1,
        "Home scrolls on the panel: its rows are kept"
    );
}
