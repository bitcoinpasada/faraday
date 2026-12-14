//! The Scan button of Faraday Demo's sidebar and rail, drawn and pressed through the Demo
//! product's frame over the fixture adapters: offered while the adapter lists a camera, opening
//! the scan with the camera's stream, and not offered with none.

use faraday_present::Pressed as _;

use super::Run;
use crate::Press;

/// The press of the sidebar's and the rail's Scan.
fn open_scan() -> Press {
    Press::App(faraday_online::Press::Device(
        faraday_device::Press::OpenScan,
    ))
}

/// Whether the press is the scan sheet's Cancel.
fn cancel(p: &Press) -> bool {
    p.kind() == "faraday-scan.Cancel"
}

/// Whether the scan sheet stands: its Cancel is drawn on the top layer.
fn sheet_up(run: &Run) -> bool {
    run.draws_where(&cancel)
}

/// The windows that carry the button: the sidebar's and the rail's.
const WINDOWS: [(u16, u16, u16); 2] = [(1920, 1080, 160), (1024, 600, 170)];

/// Invariant: With a camera listed at the Start, Faraday Demo's sidebar and rail draw Scan, and a press on it brings the scan sheet up with the camera's stream running; Cancel ends it with the camera off.
/// Regression: The Demo's Scan was drawn dimmed and took no press, whatever cameras the adapter listed, so Scan stayed greyed out on a computer with a webcam.
/// Owner: app
#[test]
fn with_a_camera_listed_scan_is_drawn_and_opens_the_scan() {
    for (w, h, dpi) in WINDOWS {
        let mut run = Run::start_cameras(w, h, dpi, &["Camera"]);
        assert!(
            run.draws_where(&|p| *p == open_scan()),
            "Scan is drawn at {w}x{h}"
        );
        assert!(!sheet_up(&run), "the sheet is not up before the press");
        run.touch(&open_scan());
        assert!(sheet_up(&run), "the scan sheet stands at {w}x{h}");
        assert!(run.fixtures.camera_running(), "the camera's stream runs");
        run.touch_where(&cancel);
        assert!(!sheet_up(&run), "Cancel put the sheet away");
        assert!(!run.fixtures.camera_running(), "the camera is off");
    }
}

/// Invariant: With no camera listed Faraday Demo's sidebar and rail offer no Scan press, and a camera listed afterwards makes it drawn.
/// Regression: Scan was offered with no camera, or never once one was listed.
/// Owner: app
#[test]
fn with_no_camera_scan_takes_no_press_until_one_is_listed() {
    for (w, h, dpi) in WINDOWS {
        let mut run = Run::start_at(w, h, dpi);
        assert!(!run.draws_where(&|p| *p == open_scan()), "none at {w}x{h}");
        run.fixtures.camera(&["Camera"]);
        run.settle();
        assert!(run.draws_where(&|p| *p == open_scan()), "listed at {w}x{h}");
    }
}
