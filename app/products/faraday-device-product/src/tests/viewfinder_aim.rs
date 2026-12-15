//! Aiming a code at the scan sheet's camera: the viewfinder enlarged and put back, the line about
//! holding a code square-on, and the choice among cameras, run whole by drawn presses, keys and
//! the fixture's cameras (`docs/QR.md` §8 items 4 and 8, `docs/SESSION-PANE.md`, the scan).

use faraday_decode::DecodePress;
use faraday_port::camera::Failure;
use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::decode_ways::{decode, open_decode};
use super::viewfinder::{
    DARK, FRAME, GROUND, LIGHT, WINDOWS, halves, open, open_scan, sampled, says, scan, scanning,
    sheet_up, square,
};
use super::{AppPress, Press, Run, with_the_key_loaded};

/// The square's width and height, as drawn.
fn size(run: &Run) -> (usize, usize) {
    let (left, top, right, bottom) = square(run);
    (right - left, bottom - top)
}

/// Whether the press is drawn on the sheet.
fn drawn(run: &Run, p: faraday_scan::Press) -> bool {
    run.draws_where(|q| *q == scan(p.clone()))
}

/// The camera sends one frame, dark on the left and light on the right, and it is drawn.
fn frame(run: &mut Run) {
    run.fixtures
        .camera_frame(FRAME.0, FRAME.1, &halves(DARK, LIGHT));
    run.settle();
}

/// Invariant: The button in the viewfinder's corner enlarges the picture over the window with only Put back beside it, the camera running on in the larger picture; Put back, Escape and Back each return the picture to its place with the sheet's own controls, and a second Escape then ends the scan with the camera off; on the small panel and both wide windows.
/// Regression: The viewfinder in the wide sheet stayed about 230 px square, so a code could not be aimed, and no press or key enlarged it.
/// Owner: app
#[test]
fn the_corner_button_enlarges_the_picture_and_every_way_back_puts_it_in_place() {
    for (w, h, dpi) in WINDOWS {
        for way in ["Put back", "Escape", "Back"] {
            let mut run = scanning(w, h, dpi);
            let plain = size(&run);
            run.touch(&scan(faraday_scan::Press::Enlarge));
            run.rest();
            let big = size(&run);
            // The plain picture is already as large as its sheet and the window hold: the
            // enlarged one is the larger still, if by a little where the window is short.
            assert!(
                big.0 * big.1 > plain.0 * plain.1,
                "{w}x{h}: enlarged {big:?} against {plain:?}"
            );
            assert!(
                drawn(&run, faraday_scan::Press::PutBack),
                "{w}x{h}: Put back is drawn"
            );
            assert!(
                !drawn(&run, faraday_scan::Press::Cancel)
                    && !drawn(&run, faraday_scan::Press::Enlarge),
                "{w}x{h}: nothing else takes a press"
            );
            assert!(run.fixtures.camera_running(), "{w}x{h}: the camera runs on");
            match way {
                "Put back" => run.touch(&scan(faraday_scan::Press::PutBack)),
                "Escape" => run.input(Input::Key(Key::Escape)),
                _ => run.input(Input::Back),
            }
            run.rest();
            assert!(sheet_up(&run), "{w}x{h}: {way} keeps the sheet");
            assert!(
                run.fixtures.camera_running(),
                "{w}x{h}: {way} keeps the camera"
            );
            assert_eq!(
                size(&run),
                plain,
                "{w}x{h}: {way} returns the picture to its size"
            );
            assert!(
                drawn(&run, faraday_scan::Press::Enlarge),
                "{w}x{h}: the corner button is back"
            );
            // Enlarged again, the camera's next frame is the larger picture.
            run.touch(&scan(faraday_scan::Press::Enlarge));
            run.rest();
            let big_square = square(&run);
            frame(&mut run);
            assert_eq!(
                sampled(&run, big_square),
                [[DARK; 3], [LIGHT; 3]],
                "{w}x{h}: the picture is drawn enlarged"
            );
            if way == "Escape" {
                // The first Escape puts the picture back; the second ends the scan.
                run.input(Input::Key(Key::Escape));
                run.rest();
                assert!(sheet_up(&run), "{w}x{h}: the first Escape keeps the scan");
                run.input(Input::Key(Key::Escape));
                run.rest();
                assert!(!sheet_up(&run), "{w}x{h}: a second Escape ends the scan");
                assert!(!run.fixtures.camera_running(), "{w}x{h}: the camera is off");
            }
        }
    }
}

/// Invariant: A lock while the picture is enlarged ends the scan: the sheet goes and the camera is off.
/// Regression: An enlarged picture outlived the lock that dropped its scan, and held the window with nothing behind it.
/// Owner: app
#[test]
fn a_lock_while_enlarged_ends_the_scan() {
    let mut run = with_the_key_loaded();
    run.paint();
    run.touch(&Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.fixtures.camera(&["Camera"]);
    open_decode(&mut run);
    run.touch(&decode(DecodePress::Scan));
    run.rest();
    assert!(sheet_up(&run), "the scan sheet stands");
    let plain = size(&run);
    run.touch(&scan(faraday_scan::Press::Enlarge));
    run.rest();
    assert!(size(&run).0 * size(&run).1 > plain.0 * plain.1, "enlarged");
    // The idle lock drops the scan whole.
    run.fixtures.advance(1_000);
    run.settle();
    run.fixtures.advance(31 * 60_000);
    run.settle();
    assert!(!sheet_up(&run), "the lock put the sheet away");
    assert!(
        !run.fixtures.camera_running(),
        "the lock turned the camera off"
    );
}

/// Invariant: A code read while the picture is enlarged ends the enlargement: the read card stands in the sheet with its own foot, and Put back is not drawn.
/// Regression: A read left the window taken by an empty enlarged picture with only Put back to press.
/// Owner: app
#[test]
fn a_read_while_enlarged_shows_the_card_in_the_sheet() {
    let mut run = Run::start();
    run.paint();
    run.fixtures.camera(&["Camera"]);
    open_decode(&mut run);
    run.touch(&decode(DecodePress::Scan));
    run.rest();
    run.touch(&scan(faraday_scan::Press::Enlarge));
    run.rest();
    assert!(drawn(&run, faraday_scan::Press::PutBack), "enlarged");
    // Decode takes a transaction: a code that is none is shown as a card, with the camera off.
    run.fixtures.camera_code(b"hello, a plain text");
    run.settle();
    run.rest();
    assert!(
        drawn(&run, faraday_scan::Press::Again),
        "the read card's Scan again is drawn"
    );
    assert!(
        !drawn(&run, faraday_scan::Press::PutBack),
        "Put back is not drawn on a card"
    );
    assert!(!run.fixtures.camera_running(), "the camera is off");
}

/// Invariant: A code the scanner sees at a readable size and does not read for four seconds gets the line "Hold it square-on, in focus, with its white margin in the frame", not before; a read, a pass that finds it too fine and a code out of view for ten frames each start the wait again, and a picture with no code seen never gets the line.
/// Regression: A code the camera saw and the decoder could not read left "Hold the QR in front of the camera" for ever, with no word on what to change.
/// Owner: app
#[test]
fn a_code_seen_and_not_read_gets_the_square_on_line_after_four_seconds() {
    let mut run = scanning(1280, 800, 160);
    frame(&mut run);
    assert!(says(&mut run, EN.scan_hold_the_code), "{:?}", run.texts());
    // A pass each second: seen, large enough, not read.
    let second = |run: &mut Run, read: bool, module_px: f32| {
        run.fixtures.camera_seen_at(read, module_px, true);
        frame(run);
        run.fixtures.advance(1_000);
        run.settle();
    };
    for _ in 0..3 {
        second(&mut run, false, 8.0);
    }
    assert!(
        !says(&mut run, EN.scan_hold_square_hint),
        "not before four seconds: {:?}",
        run.texts()
    );
    run.fixtures.advance(1_000);
    second(&mut run, false, 8.0);
    assert!(
        says(&mut run, EN.scan_hold_square_hint),
        "after four seconds: {:?}",
        run.texts()
    );
    // A read starts the wait again: no line right after it.
    run.fixtures.camera_seen_at(true, 8.0, true);
    frame(&mut run);
    assert!(
        !says(&mut run, EN.scan_hold_square_hint),
        "a read took the line away"
    );
    // A pass that finds it too fine starts it again too.
    for _ in 0..3 {
        second(&mut run, false, 8.0);
    }
    second(&mut run, false, 1.5);
    for _ in 0..3 {
        second(&mut run, false, 1.5);
    }
    assert!(
        !says(&mut run, EN.scan_hold_square_hint),
        "a code too fine for the camera is not told to be held square: {:?}",
        run.texts()
    );
}

/// Invariant: A code out of view for more than ten preview frames starts the wait for the square-on line again, and a picture that never shows a code never gets it.
/// Regression: The wait ran on across a code leaving the picture, so the line came at the first code seen after a long wait.
/// Owner: app
#[test]
fn a_code_out_of_view_or_never_seen_does_not_bring_the_line() {
    let mut run = scanning(1024, 600, 170);
    // Ten seconds of picture with no code seen: only the first line.
    for _ in 0..10 {
        frame(&mut run);
        run.fixtures.advance(1_000);
        run.settle();
    }
    assert!(says(&mut run, EN.scan_hold_the_code), "{:?}", run.texts());
    assert!(!says(&mut run, EN.scan_hold_square_hint));
    // A code seen, then eleven frames with none, then seen again: the wait began at the second sight.
    run.fixtures.camera_seen_at(false, 8.0, true);
    frame(&mut run);
    run.fixtures.advance(3_000);
    run.settle();
    for _ in 0..11 {
        frame(&mut run);
    }
    run.fixtures.camera_seen_at(false, 8.0, true);
    frame(&mut run);
    run.fixtures.advance(3_000);
    run.settle();
    assert!(
        !says(&mut run, EN.scan_hold_square_hint),
        "six seconds in all, three since it came back: {:?}",
        run.texts()
    );
    run.fixtures.advance(1_500);
    frame(&mut run);
    assert!(
        says(&mut run, EN.scan_hold_square_hint),
        "four seconds since it came back: {:?}",
        run.texts()
    );
}

/// Invariant: With two cameras listed the sheet draws both by name under the picture with the one read marked; a press on the other turns the first off and asks for it, so the picture is the other camera's and a frame of the first is not drawn; the choice is kept for the next scan, and with one camera no choice is drawn; on the small panel and both wide windows.
/// Regression: A computer with two cameras always read the first, and a person whose first camera was the wrong one could not scan.
/// Owner: app
#[test]
fn two_cameras_are_a_choice_and_choosing_switches_the_picture() {
    for (w, h, dpi) in WINDOWS {
        let mut run = Run::start_cameras(w, h, dpi, &["Front", "Back"]);
        run.paint();
        open(&mut run);
        assert!(says(&mut run, "Front") && says(&mut run, "Back"), "{w}x{h}");
        assert_eq!(run.fixtures.camera_reading(), Some("Front"), "{w}x{h}");
        let square = square(&run);
        run.fixtures
            .camera_frame_of("Front", FRAME.0, FRAME.1, &halves(DARK, DARK));
        run.settle();
        assert_eq!(
            sampled(&run, square)[0],
            [DARK; 3],
            "{w}x{h}: Front's picture"
        );
        run.touch(&scan(faraday_scan::Press::Camera(1)));
        run.rest();
        assert_eq!(run.fixtures.camera_reading(), Some("Back"), "{w}x{h}");
        assert_eq!(
            sampled(&run, square),
            [GROUND; 2],
            "{w}x{h}: the first picture went"
        );
        // Front's frames are no longer the picture; Back's are.
        run.fixtures
            .camera_frame_of("Front", FRAME.0, FRAME.1, &halves(DARK, DARK));
        run.settle();
        assert_eq!(
            sampled(&run, square),
            [GROUND; 2],
            "{w}x{h}: Front sends none"
        );
        run.fixtures
            .camera_frame_of("Back", FRAME.0, FRAME.1, &halves(LIGHT, LIGHT));
        run.settle();
        assert_eq!(
            sampled(&run, square)[0],
            [LIGHT; 3],
            "{w}x{h}: Back's picture"
        );
        // Kept for the session: the next scan opens on Back.
        run.touch(&scan(faraday_scan::Press::Cancel));
        run.rest();
        assert!(!run.fixtures.camera_running());
        // Opened again where it was opened: the sidebar's or rail's Scan, else Decode's.
        if run.draws_where(|p| *p == open_scan()) {
            run.touch(&open_scan());
        } else {
            run.touch(&decode(DecodePress::Scan));
        }
        run.rest();
        assert_eq!(run.fixtures.camera_reading(), Some("Back"), "{w}x{h}: kept");
    }
    let mut one = Run::start_cameras(1280, 800, 160, &["Only"]);
    open(&mut one);
    assert!(
        !drawn(&one, faraday_scan::Press::Camera(0)),
        "with one camera no choice is drawn"
    );
    assert_eq!(one.fixtures.camera_reading(), Some("Only"));
}

/// Invariant: A camera another app holds leaves the choice drawn, and choosing the other camera starts it.
/// Regression: The choice was drawn only while a picture came, so the person with the wrong camera in use had no way to the right one.
/// Owner: app
#[test]
fn a_camera_in_use_leaves_the_choice_to_pick_another() {
    let mut run = Run::start_cameras(1280, 800, 160, &["Front", "Back"]);
    run.paint();
    run.fixtures.camera_refuses(Some(Failure::InUse));
    open(&mut run);
    assert!(says(&mut run, EN.scan_camera_in_use), "{:?}", run.texts());
    assert!(
        drawn(&run, faraday_scan::Press::Camera(1)),
        "the choice stays"
    );
    run.fixtures.camera_refuses(None);
    run.touch(&scan(faraday_scan::Press::Camera(1)));
    run.rest();
    assert_eq!(run.fixtures.camera_reading(), Some("Back"));
    assert!(!says(&mut run, EN.scan_camera_in_use), "{:?}", run.texts());
}
