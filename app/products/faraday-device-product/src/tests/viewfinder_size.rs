//! The scan sheet's picture on the desktop windows: large enough to aim a code by, with the title
//! and the ways in still on the window (`docs/DESIGN.md` §5, Scanner).

use faraday_strings::EN;

use super::viewfinder::{open_in_sheet, says, scanning_in_sheet, sheet_up, square};

/// Invariant: On a desktop window the camera's picture in the scan sheet (Decode's Scan; the sidebar's stands in the session pane) takes at least a third of the window's width, not the width of a small dialog, on both wide windows; the sheet's title and Cancel are still drawn, and the picture is the camera's shape, wider than it is tall by a third.
/// Regression: The desktop's scan sheet was a small dialog about 230 dp wide, so the picture was a small square where main's was 640 by 480 dp (owner, 2026-12-10).
/// Owner: app
#[test]
fn the_picture_on_a_desktop_window_is_not_a_small_dialogs() {
    for (w, h, dpi) in [(1280u16, 800u16, 160u16), (1024, 600, 170)] {
        let mut run = scanning_in_sheet(w, h, dpi);
        assert!(sheet_up(&run), "{w}x{h}: Cancel is drawn");
        assert!(
            says(&mut run, EN.scan_title_psbt),
            "{w}x{h}: the title is drawn"
        );
        let (left, top, right, bottom) = square(&run);
        let (pw, ph) = (right - left + 1, bottom - top + 1);
        assert!(
            pw * 3 >= usize::from(w),
            "{w}x{h}: the picture is {pw} px wide"
        );
        // 4:3, as the camera's own.
        assert!(
            (pw * 3).abs_diff(ph * 4) <= 8,
            "{w}x{h}: {pw} by {ph} px is not 4:3"
        );
        assert!(
            bottom < usize::from(h),
            "{w}x{h}: the picture is on the window"
        );
    }
}

/// Invariant: Where the window is tall enough for the picture at its largest, the desktop's picture is wider than two fifths of the window; the same sheet opened again after Cancel is as large.
/// Regression: The desktop's scan sheet was a small dialog about 230 dp wide, so the picture was a small square where main's was 640 by 480 dp (owner, 2026-12-10).
/// Owner: app
#[test]
fn a_tall_desktop_window_holds_the_picture_at_two_fifths_of_its_width() {
    let mut run = scanning_in_sheet(1280, 800, 160);
    let (left, _, right, _) = square(&run);
    let first = right - left;
    assert!(first * 5 >= 1280 * 2, "the picture is {first} px wide");
    run.touch(&super::viewfinder::scan(faraday_scan::Press::Cancel));
    run.rest();
    open_in_sheet(&mut run);
    let (left, _, right, _) = square(&run);
    assert_eq!(right - left, first, "the picture opens as large again");
}
