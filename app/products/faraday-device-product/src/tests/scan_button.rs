//! The Scan button of the sidebar and the rail, drawn and pressed through the device product's
//! frame over the fixture adapters: offered while the adapter lists a camera, opening the scan
//! with the camera's stream, and not offered with none (`docs/HOME.md`, the sidebar's Scan).

use super::{AppPress, Press, Run};

/// The press of the sidebar's and the rail's Scan.
fn open_scan() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::OpenScan))
}

/// A window that carries the button: the rail's.
const WINDOW: (u16, u16, u16) = (1024, 600, 170);

/// Invariant: A camera that is listed after the Start (plugged in, found late) makes Scan drawn, and the list going empty takes it away again.
/// Regression: Scan never read the cameras listed, so it stayed as it was drawn at the Start.
/// Owner: app
#[test]
fn scan_follows_the_cameras_listed() {
    let (w, h, dpi) = WINDOW;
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
