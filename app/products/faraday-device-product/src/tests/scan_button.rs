//! The Scan button of the sidebar and the rail, drawn and pressed through the device product's
//! frame over the fixture adapters: offered while the adapter lists a camera, opening the scan
//! with the camera's stream, and not offered with none (`docs/HOME.md`, the sidebar's Scan).

use faraday_strings::EN;

use super::{AppPress, Press, Run};

/// The press of the sidebar's and the rail's Scan.
fn open_scan() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::OpenScan))
}

/// The scan sheet's own control `p`.
fn scan(p: faraday_scan::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Scan(p)))
}

/// Whether the scan sheet stands: its Cancel is drawn on the top layer.
fn sheet_up(run: &Run) -> bool {
    run.draws_where(|p| *p == scan(faraday_scan::Press::Cancel))
}

/// The windows that carry the button: the sidebar's and the rail's.
const WINDOWS: [(u16, u16, u16); 2] = [(1920, 1080, 160), (1024, 600, 170)];

/// Invariant: With a camera listed at the Start, the sidebar's and the rail's Scan is drawn and a press on it brings the scan sheet up with the camera's stream running; Cancel ends it with the camera off.
/// Regression: The sidebar's Scan was drawn dimmed and took no press and the rail drew none, whatever cameras the adapter listed, so Scan stayed greyed out on a laptop with a webcam.
/// Owner: app
#[test]
fn with_a_camera_listed_scan_is_drawn_and_opens_the_scan() {
    for (w, h, dpi) in WINDOWS {
        let mut run = Run::start_cameras(w, h, dpi, &["Camera"]);
        assert!(
            run.draws_where(|p| *p == open_scan()),
            "Scan is drawn at {w}x{h}"
        );
        assert!(!sheet_up(&run), "the sheet is not up before the press");
        run.touch(&open_scan());
        assert!(sheet_up(&run), "the scan sheet stands at {w}x{h}");
        assert!(run.fixtures.camera_running(), "the camera's stream runs");
        run.touch(&scan(faraday_scan::Press::Cancel));
        assert!(!sheet_up(&run), "Cancel put the sheet away");
        assert!(!run.fixtures.camera_running(), "the camera is off");
    }
}

/// Invariant: A camera that is listed after the Start (plugged in, found late) makes Scan drawn, and the list going empty takes it away again.
/// Regression: Scan never read the cameras listed, so it stayed as it was drawn at the Start.
/// Owner: app
#[test]
fn scan_follows_the_cameras_listed() {
    for (w, h, dpi) in WINDOWS {
        let mut run = Run::start_at(w, h, dpi);
        assert!(
            !run.draws_where(|p| *p == open_scan()),
            "none yet at {w}x{h}"
        );
        run.fixtures.camera(&["Camera"]);
        run.settle();
        assert!(run.draws_where(|p| *p == open_scan()), "listed at {w}x{h}");
        run.fixtures.camera(&[]);
        run.settle();
        assert!(
            !run.draws_where(|p| *p == open_scan()),
            "unlisted at {w}x{h}"
        );
    }
}

/// Invariant: With no camera listed the sidebar and the rail offer no Scan press, and the sidebar still draws its Scan label, dimmed.
/// Regression: Scan was offered with no camera, and opened a sheet that could only say there was none.
/// Owner: app
#[test]
fn with_no_camera_scan_takes_no_press() {
    let mut run = Run::start_at(1920, 1080, 160);
    run.watch_text();
    assert!(!run.draws_where(|p| *p == open_scan()));
    assert!(
        run.texts().iter().any(|t| t == EN.home_scan),
        "the sidebar still shows its Scan: {:?}",
        run.texts()
    );
    let rail = Run::start_at(1024, 600, 170);
    assert!(!rail.draws_where(|p| *p == open_scan()));
}
