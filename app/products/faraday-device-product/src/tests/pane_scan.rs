//! The sidebar's Scan on the wide layout stands in the session pane's place, the page beside it
//! live (`docs/SESSION-PANE.md`, the scan in the pane).

use faraday_port::event::{Input, Key};
use faraday_strings::{EN, fill};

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

/// Invariant: A menu that comes over the page while the sidebar's Scan stands in the pane ends the scan and turns the camera off by that one press, and the menu stands: the scan's end is a fact the page lays, which puts no menu away.
/// Regression: The scan in the pane kept running under the Power menu's sheet, and once it ended the menu went with it, so the power button took two presses (the commit that fixed it).
/// Owner: app
#[test]
fn a_menu_over_the_page_ends_the_scan_in_the_pane_and_stays() {
    let mut run = scanning_at((1920, 1080, 160));
    assert_eq!(run.sheets(), 0);
    run.touch(&Press::App(AppPress::PowerMenu));
    run.after_the_slide();
    assert!(
        !run.fixtures.camera_running(),
        "a menu over the page ends the scan: {:?}",
        run.texts()
    );
    assert!(
        !run.texts().iter().any(|t| t == EN.scan_scan_a_qr_code),
        "the pane's scan is gone: {:?}",
        run.texts()
    );
    assert_eq!(run.sheets(), 1, "the menu stands: {:?}", run.texts());
    assert!(
        run.texts().iter().any(|t| t == EN.nav_power_off),
        "its rows are drawn: {:?}",
        run.texts()
    );
}

/// Whether the read card stands: the line it opens with, an address read on Home's scan.
fn card_up(run: &Run) -> bool {
    let line = fill(EN.read_not_here, &[EN.read_address]);
    run.texts().iter().any(|t| *t == line)
}

/// The idle warning's Stay, as drawn.
fn stay() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    )))
}

/// Time passes a minute at a time until the idle warning stands over the page.
fn warned(run: &mut Run) {
    for _ in 0..90 {
        if run.sheets() > 0 {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    run.rest();
    assert_eq!(run.sheets(), 1, "the idle warning came up");
}

/// The pane's scan on a wide window with an address read: its card stands.
fn card_in_the_pane() -> Run {
    let mut run = scanning_at((1920, 1080, 160));
    run.fixtures.camera_code(b"bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq");
    run.settle();
    run.rest();
    assert!(card_up(&run), "the read card stands: {:?}", run.texts());
    assert_eq!(run.sheets(), 0, "no sheet comes over the page");
    run
}

/// Invariant: A card read in the sidebar's scan stands after the idle warning's Stay, as does a scan that has read nothing yet with its camera on; a lock the warning runs out into wipes the card.
/// Regression: Any sheet over the page ended the pane's scan, so the idle warning wiped a read card though `main` kept it under the warning (the commit that fixed it).
/// Owner: app
#[test]
fn a_card_in_the_pane_stands_after_the_idle_warnings_stay() {
    let mut run = card_in_the_pane();
    warned(&mut run);
    run.touch(&stay());
    run.rest();
    assert_eq!(run.sheets(), 0, "Stay put the warning away");
    assert!(card_up(&run), "the card is there after Stay");

    // A scan that has read nothing yet goes on reading: with a key loaded, the idle lock warns.
    let mut run = super::key_typed_on(
        Run::start_cameras(1920, 1080, 160, &["Camera"]),
        super::ORDINARY,
    );
    run.watch_text();
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running(), "the scan runs");
    warned(&mut run);
    assert!(
        run.fixtures.camera_running(),
        "the camera runs under the warning"
    );
    run.touch(&stay());
    run.rest();
    assert!(run.fixtures.camera_running(), "and after Stay");
    assert!(has(&run, &cancel()), "the scan stands in the pane");

    // The warning run out is the lock: nothing of the card is left.
    let mut run = card_in_the_pane();
    warned(&mut run);
    run.fixtures.advance(6 * 60_000);
    run.settle();
    run.rest();
    assert!(!card_up(&run), "the lock wiped the card");
    assert!(!run.fixtures.camera_running());
}

/// Invariant: A menu that comes over the page ends a read card in the pane's scan and wipes it.
/// Regression: Letting the idle warning keep the card must not let another sheet keep it (the commit that fixed it).
/// Owner: app
#[test]
fn another_sheet_over_the_page_still_wipes_the_card_in_the_pane() {
    let mut run = card_in_the_pane();
    run.touch(&Press::App(AppPress::PowerMenu));
    run.after_the_slide();
    assert!(!card_up(&run), "the card is gone: {:?}", run.texts());
    assert_eq!(run.sheets(), 1, "the menu stands");
}
