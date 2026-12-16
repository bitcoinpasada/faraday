//! The sidebar's Scan on the wide layout stands in the session pane's place, the page beside it
//! live (`docs/SESSION-PANE.md`, the scan in the pane).

use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::home_scan::{open_scan, scanning_at};
use super::{AppPress, Press, Run, has};

fn cancel() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Scan(
        faraday_scan::Press::Cancel,
    )))
}

/// Invariant: On a wide window with one camera the sidebar's Scan opens in the session pane's place and no sheet comes over the page; Cancel, Escape and a move to another page each end it and turn the camera off, and the page beside it takes presses while it runs.
/// Regression: The sidebar's Scan always opened the scan sheet, which frosted the page and hid the pane, where `main` stood the scan in the pane (the commit that fixed it).
/// Owner: app
#[test]
fn the_sidebars_scan_stands_in_the_pane_beside_a_live_page_and_every_way_out_ends_it() {
    let mut run = scanning_at((1920, 1080, 160));
    assert_eq!(run.sheets(), 0, "no sheet comes over the page");
    assert!(
        run.texts().iter().any(|t| t == EN.scan_scan_a_qr_code),
        "the pane's place holds the scan: {:?}",
        run.texts()
    );
    assert!(has(&run, &cancel()), "Cancel is drawn in the pane");
    // Cancel ends it.
    run.touch(&cancel());
    assert!(
        !run.fixtures.camera_running(),
        "Cancel turns the camera off"
    );
    // Escape ends it.
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running());
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(!run.fixtures.camera_running(), "Escape ends the scan");
    // A move to another page leaves the scan behind: the page beside it was live.
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running());
    run.touch(&Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::TOOLS,
    ))));
    run.rest();
    assert!(!run.fixtures.camera_running(), "another page ends the scan");
    assert_eq!(run.sheets(), 0);
}

/// Invariant: Where the window offers more than one camera the sidebar's Scan opens the scan sheet, which holds the choice among them, and where the page stood no pane (the phone-size window) it opens the sheet too.
/// Regression: `main` stood the scan in the pane only with no camera to choose between and the pane beside the page (the commit that fixed it).
/// Owner: app
#[test]
fn two_cameras_or_no_pane_keep_the_scan_in_the_sheet() {
    let mut run = Run::start_cameras(1920, 1080, 160, &["Front", "Back"]);
    run.touch(&open_scan());
    assert_eq!(run.sheets(), 1, "two cameras: the sheet has the chooser");
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Scan,
    ))));
    assert_eq!(run.sheets(), 1, "no pane on the compact window: the sheet");
}

/// Invariant: A menu or sheet that comes over the page while the sidebar's Scan stands in the pane ends the scan and turns the camera off: the pane's scan is the page's, and a sheet over it would leave a camera running under a frosted page. The control that was pressed still answers on its next press.
/// Regression: The scan in the pane kept running under the Power menu's sheet, its card still held (the commit that fixed it).
/// Owner: app
#[test]
fn a_sheet_over_the_page_ends_the_scan_in_the_pane() {
    let mut run = scanning_at((1920, 1080, 160));
    assert_eq!(run.sheets(), 0);
    run.touch(&Press::App(AppPress::PowerMenu));
    run.after_the_slide();
    assert!(
        !run.fixtures.camera_running(),
        "a sheet over the page ends the scan: {:?}",
        run.texts()
    );
    assert!(
        !run.texts().iter().any(|t| t == EN.scan_scan_a_qr_code),
        "the pane's scan is gone: {:?}",
        run.texts()
    );
    // The power button answers again at its next press.
    run.touch(&Press::App(AppPress::PowerMenu));
    run.after_the_slide();
    assert_eq!(run.sheets(), 1, "the menu stands: {:?}", run.texts());
}
