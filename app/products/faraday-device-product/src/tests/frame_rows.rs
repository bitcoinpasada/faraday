//! On the device a frame hands the panel the rows it changed, and a panel that takes only those
//! rows shows every frame whole (spec 02 §5, `docs/FRAMES.md` §1 step 4).

use faraday_port::values::Orientation;

use super::rotation_turns::{in_view, rotation};
use super::{Input, Run, settings_row};

/// The panel, given only the rows each frame said, shows the frame drawn.
fn shows_whole(run: &Run, step: &str) {
    assert!(
        run.fixtures.panel() == run.last(),
        "{step}: the panel shows the frame drawn"
    );
}

/// The clock moves on a tenth of a second at a time, the panel checked at each frame.
fn ticks(run: &mut Run, step: &str) {
    for tick in 0..8 {
        run.fixtures.advance(100);
        run.settle();
        shows_whole(run, &format!("{step}, {tick} tenths on"));
    }
}

/// Invariant: On the device's 1024 by 600 panel, a panel that takes only the rows each frame says it changed shows every frame whole through Settings opened from Home, a scroll, a turn to portrait and back, and Back; the frame after a turn says the whole display.
/// Regression: Every frame said the whole display changed, so the panel compared or converted every row of the frame; a list that left out a row the frame changed would leave a stripe of the picture before on the panel.
/// Owner: app
#[test]
fn the_panel_given_only_the_rows_said_shows_every_frame_whole() {
    let mut run = Run::start_at(1024, 600, 170);
    run.paint();
    shows_whole(&run, "the start");
    run.touch(&settings_row());
    shows_whole(&run, "Settings pressed");
    ticks(&mut run, "Settings");
    in_view(&mut run, &rotation(Orientation::Portrait));
    shows_whole(&run, "Settings scrolled");
    run.touch(&rotation(Orientation::Portrait));
    assert_eq!(
        run.fixtures.said(),
        &[(0, 1024)],
        "the turn: the whole display"
    );
    shows_whole(&run, "portrait");
    ticks(&mut run, "portrait");
    in_view(&mut run, &rotation(Orientation::Landscape));
    run.touch(&rotation(Orientation::Landscape));
    assert_eq!(
        run.fixtures.said(),
        &[(0, 600)],
        "the turn back: the whole display"
    );
    ticks(&mut run, "landscape");
    run.input(Input::Back);
    shows_whole(&run, "Back");
    ticks(&mut run, "Home");
}
