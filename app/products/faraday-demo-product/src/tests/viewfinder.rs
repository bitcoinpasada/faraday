//! Faraday Demo's scan sheet shows the picture its camera sends, in the square, newest frame
//! first, and says why when the camera gives none (`docs/QR.md` §8 items 4 and 6).

use faraday_port::camera::Failure;
use faraday_strings::EN;

use super::Run;
use crate::Press;

/// The ground the picture comes on, before the first frame (`VIEWFINDER_BAND`).
const GROUND: [u8; 3] = [0x05, 0x08, 0x0b];
const DARK: u8 = 40;
const LIGHT: u8 = 220;
/// The frame's size: the square's own shape, so nothing of it is cropped.
const FRAME: (u16, u16) = (64, 48);
/// The window's width in pixels (`Run::start`).
const WIDTH: usize = 1024;

/// The press of the sidebar's and the rail's Scan.
fn open_scan() -> Press {
    Press::App(faraday_online::Press::Device(
        faraday_device::Press::OpenScan,
    ))
}

/// Whether the press is the scan sheet's Cancel.
fn cancel(p: &Press) -> bool {
    use faraday_present::Pressed as _;
    p.kind() == "faraday-scan.Cancel"
}

/// A run with a camera listed and the scan sheet opened by the rail's Scan.
fn scanning() -> Run {
    let mut run = Run::start_cameras(1024, 600, 170, &["Camera"]);
    run.touch(&open_scan());
    rest(&mut run);
    assert!(run.draws_where(&cancel), "the scan sheet stands");
    run
}

/// Lets the sheet's opening finish: half a second, a frame each tenth of it.
fn rest(run: &mut Run) {
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
}

fn rgb(run: &Run, x: usize, y: usize) -> [u8; 3] {
    let at = (y * WIDTH + x) * 4;
    [run.last[at], run.last[at + 1], run.last[at + 2]]
}

/// The square as drawn before any frame: `(left, top, right, bottom)` of the rows that hold a run
/// of the ground colour.
fn square(run: &Run) -> (usize, usize, usize, usize) {
    let height = run.last.len() / 4 / WIDTH;
    let (mut left, mut top, mut right, mut bottom) = (WIDTH, height, 0, 0);
    for y in 0..height {
        let ground: Vec<usize> = (0..WIDTH).filter(|&x| rgb(run, x, y) == GROUND).collect();
        if ground.len() >= 60 {
            top = top.min(y);
            bottom = bottom.max(y);
            left = left.min(ground[0]);
            right = right.max(ground[ground.len() - 1]);
        }
    }
    assert!(right > left && bottom > top, "no square is drawn");
    (left, top, right, bottom)
}

/// What the square shows a third of the way down, a quarter and three quarters across.
fn sampled(run: &Run, (left, top, right, bottom): (usize, usize, usize, usize)) -> [[u8; 3]; 2] {
    let (w, h) = (right - left, bottom - top);
    let y = top + h / 3;
    [rgb(run, left + w / 4, y), rgb(run, left + w * 3 / 4, y)]
}

/// The frame the camera sends: dark on its left half, light on its right.
fn halves(left: u8, right: u8) -> Vec<u8> {
    let (w, h) = (usize::from(FRAME.0), usize::from(FRAME.1));
    (0..w * h)
        .map(|i| if i % w < w / 2 { left } else { right })
        .collect()
}

/// Invariant: In Faraday Demo, the frames its camera sends are the picture in the scan sheet's square, the newest replacing the one before, and the picture is gone once Cancel ends the scan.
/// Regression: The Demo's camera frames were dropped on the way to the scan sheet, so the square stayed empty on a laptop with a webcam.
/// Owner: app
#[test]
fn the_demos_camera_frames_are_the_picture_in_the_square() {
    let mut run = scanning();
    let square = square(&run);
    assert_eq!(sampled(&run, square), [GROUND; 2], "before a frame");
    run.fixtures
        .camera_frame(FRAME.0, FRAME.1, &halves(DARK, LIGHT));
    run.settle();
    assert_eq!(sampled(&run, square), [[DARK; 3], [LIGHT; 3]]);
    run.fixtures
        .camera_frame(FRAME.0, FRAME.1, &halves(LIGHT, DARK));
    run.settle();
    assert_eq!(
        sampled(&run, square),
        [[LIGHT; 3], [DARK; 3]],
        "the newer frame"
    );
    run.touch_where(&cancel);
    run.touch(&open_scan());
    rest(&mut run);
    assert_eq!(
        sampled(&run, square),
        [GROUND; 2],
        "the scan opened again draws no earlier picture"
    );
}

/// Invariant: In Faraday Demo, a camera another app holds says so in the square, and the sheet keeps its Cancel.
/// Regression: Every failure of the Demo's camera read the one line, or "Starting the camera" for ever.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn a_camera_another_app_holds_says_so_in_the_square() {
    let mut run = Run::start_cameras(1024, 600, 170, &["Camera"]);
    run.fixtures.camera_refuses(Some(Failure::InUse));
    run.touch(&open_scan());
    run.runtime.record_ink(true);
    rest(&mut run);
    // The line wraps in the square: its texts read as the line once joined.
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(texts.join(" ").contains(EN.scan_camera_in_use), "{texts:?}");
    assert!(run.draws_where(&cancel), "Cancel is kept");
}

/// Invariant: In Faraday Demo with two cameras listed the scan sheet draws both by name; a press on the other turns the first off and asks for it, so the picture is the other camera's and the first camera's frames are not drawn; with one camera no choice is drawn.
/// Regression: The Demo on a laptop with two cameras always read the first, and the person with the wrong one first had no way to scan.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn the_demo_lets_the_person_choose_between_two_cameras() {
    let camera = |i: usize| {
        Press::App(faraday_online::Press::Device(faraday_device::Press::Scan(
            faraday_scan::Press::Camera(i),
        )))
    };
    let mut run = Run::start_cameras(1024, 600, 170, &["Front", "Back"]);
    run.touch(&open_scan());
    run.runtime.record_ink(true);
    rest(&mut run);
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink).join(" ");
    assert!(texts.contains("Front") && texts.contains("Back"), "{texts}");
    assert_eq!(run.fixtures.camera_reading(), Some("Front"));
    let square = square(&run);
    run.touch(&camera(1));
    rest(&mut run);
    assert_eq!(run.fixtures.camera_reading(), Some("Back"));
    run.fixtures
        .camera_frame_of("Front", FRAME.0, FRAME.1, &halves(DARK, DARK));
    run.settle();
    assert_eq!(sampled(&run, square), [GROUND; 2], "Front sends none now");
    run.fixtures
        .camera_frame_of("Back", FRAME.0, FRAME.1, &halves(LIGHT, LIGHT));
    run.settle();
    assert_eq!(sampled(&run, square)[0], [LIGHT; 3], "Back's picture");
    let mut one = Run::start_cameras(1024, 600, 170, &["Only"]);
    one.touch(&open_scan());
    rest(&mut one);
    assert!(!one.draws_where(&|p| *p == camera(0)), "no choice with one");
}
