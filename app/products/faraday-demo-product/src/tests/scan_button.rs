//! The Scan button of Faraday Demo's sidebar and rail, drawn and pressed through the Demo
//! product's frame over the fixture adapters: offered while the adapter lists a camera, opening
//! the scan with the camera's stream, and not offered with none.

use super::Run;
use crate::Press;

/// The press of the sidebar's and the rail's Scan.
fn open_scan() -> Press {
    Press::App(faraday_online::Press::Device(
        faraday_device::Press::OpenScan,
    ))
}

/// Invariant: With no camera listed Faraday Demo's sidebar offers no Scan press, and a camera listed afterwards makes it drawn.
/// Regression: Scan was offered with no camera, or never once one was listed.
/// Owner: app
#[test]
fn with_no_camera_scan_takes_no_press_until_one_is_listed() {
    let mut run = Run::start_at(1920, 1080, 160);
    assert!(!run.draws_where(&|p| *p == open_scan()), "none yet");
    run.fixtures.camera(&["Camera"]);
    run.settle();
    assert!(run.draws_where(&|p| *p == open_scan()), "listed");
}
