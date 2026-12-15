//! The Pi's Home in Faraday Demo on the 480 by 640 panel (`docs/LAYOUT.md` §4, §15): its places
//! open by their rows and Scan floats and opens the camera.

use super::Run;
use crate::Press;

fn home(press: faraday_home::Press) -> Press {
    Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
        press,
    )))
}

/// Invariant: Faraday Demo's small Home opens a place by its row and the floating Scan turns the camera on, with the strip under the page.
/// Regression: The Demo's frame left the Pi's Home as a grid with no Scan, so the scanner could not be opened from it.
/// Owner: app
#[test]
fn the_demos_small_home_opens_places_by_rows_and_scan_opens_the_camera() {
    let home_page = |run: &Run| run.page();
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    let first = home_page(&run);
    run.touch(&home(faraday_home::Press::Place(
        faraday_home::Place::Tools,
    )));
    assert_ne!(run.page(), first, "the Tools row opened its page");

    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    run.touch(&home(faraday_home::Press::Scan));
    assert!(run.fixtures.camera_running(), "Scan turned the camera on");
}
