//! The scan sheet's viewfinder, run whole by drawn presses and the fixture's camera: the picture
//! the camera sends is what the square shows, newest frame first, and every reason the camera
//! gives none is said in the square (`docs/QR.md` §8 items 4 and 6).

use faraday_decode::DecodePress;
use faraday_port::camera::Failure;
use faraday_strings::EN;

use super::decode_ways::{decode, open_decode};
use super::{AppPress, Press, Run};

/// The ground the picture comes on, before the first frame (`VIEWFINDER_BAND`).
pub(super) const GROUND: [u8; 3] = [0x05, 0x08, 0x0b];
/// The brackets while a read code is in view (`VIEWFINDER_READ`).
pub(super) const READ: [u8; 3] = [0x4c, 0xd9, 0x7b];
/// The grey levels of the frame the camera sends: its left half and its right half.
pub(super) const DARK: u8 = 40;
pub(super) const LIGHT: u8 = 220;
/// The frame's size: the square's own shape, so nothing of it is cropped.
pub(super) const FRAME: (u16, u16) = (64, 48);

/// The scan sheet's own control `p`.
pub(super) fn scan(p: faraday_scan::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Scan(p)))
}

/// Whether the scan sheet stands: its Cancel is drawn on the top layer.
pub(super) fn sheet_up(run: &Run) -> bool {
    run.draws_where(|p| *p == scan(faraday_scan::Press::Cancel))
}

/// The sidebar's and the rail's Scan, which a wide window carries.
pub(super) fn open_scan() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::OpenScan))
}

/// The scan sheet opened as a person opens it on this window: the sidebar's or the rail's Scan
/// where it is drawn, else Decode's Scan on the small panel.
pub(super) fn open(run: &mut Run) {
    if run.draws_where(|p| *p == open_scan()) {
        run.touch(&open_scan());
    } else {
        open_decode(run);
        run.touch(&decode(DecodePress::Scan));
    }
    run.rest();
    assert!(sheet_up(run), "the scan sheet stands");
}

/// The scan sheet opened where it stands as a sheet on every window: Decode's own Scan (the
/// sidebar's Scan stands in the session pane on the wide windows).
pub(super) fn open_in_sheet(run: &mut Run) {
    let check = Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::CHECK,
    )));
    if run.draws_where(|p| *p == check) {
        // The sidebar's destinations stand on the wide windows, where Home has no tiles.
        run.touch(&check);
        run.touch(&Press::App(AppPress::Device(
            faraday_device::Press::Checks(faraday_checks_area::Press::Check(
                faraday_kernel::Tool::Decode,
            )),
        )));
        run.watch_text();
    } else {
        open_decode(run);
    }
    run.touch(&decode(DecodePress::Scan));
    run.rest();
    assert!(sheet_up(run), "the scan sheet stands");
}

/// A run on this window with a camera listed, and the scan sheet open as a sheet.
pub(super) fn scanning_in_sheet(width: u16, height: u16, dpi: u16) -> Run {
    let mut run = Run::start_cameras(width, height, dpi, &["Camera"]);
    run.paint();
    open_in_sheet(&mut run);
    assert!(run.fixtures.camera_running(), "the camera is on");
    run
}

/// A run on this window with a camera listed, and the scan sheet open.
pub(super) fn scanning(width: u16, height: u16, dpi: u16) -> Run {
    let mut run = Run::start_cameras(width, height, dpi, &["Camera"]);
    run.paint();
    open(&mut run);
    assert!(run.fixtures.camera_running(), "the camera is on");
    run
}

/// The windows of the small panel and the two wide ones.
pub(super) const WINDOWS: [(u16, u16, u16); 3] =
    [(480, 640, 286), (1024, 600, 170), (1280, 800, 160)];

/// The frame the camera sends: dark on its left half, light on its right.
pub(super) fn halves(left: u8, right: u8) -> Vec<u8> {
    let (w, h) = (usize::from(FRAME.0), usize::from(FRAME.1));
    (0..w * h)
        .map(|i| if i % w < w / 2 { left } else { right })
        .collect()
}

pub(super) fn rgb(run: &Run, x: usize, y: usize) -> [u8; 3] {
    let at = (y * usize::from(run.size.0) + x) * 4;
    [run.last()[at], run.last()[at + 1], run.last()[at + 2]]
}

/// The square the picture comes in, as drawn before any frame: the rows that hold a run of the
/// ground colour, and the columns of that run. `(left, top, right, bottom)`.
pub(super) fn square(run: &Run) -> (usize, usize, usize, usize) {
    let (w, h) = (usize::from(run.size.0), usize::from(run.size.1));
    let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
    for y in 0..h {
        let ground: Vec<usize> = (0..w).filter(|&x| rgb(run, x, y) == GROUND).collect();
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

/// What the square shows a third of the way down, a quarter and three quarters of the way across.
pub(super) fn sampled(
    run: &Run,
    (left, top, right, bottom): (usize, usize, usize, usize),
) -> [[u8; 3]; 2] {
    let (w, h) = (right - left, bottom - top);
    let y = top + h / 3;
    [rgb(run, left + w / 4, y), rgb(run, left + w * 3 / 4, y)]
}

/// The pixels of `colour` the square holds.
pub(super) fn count(
    run: &Run,
    (left, top, right, bottom): (usize, usize, usize, usize),
    colour: [u8; 3],
) -> usize {
    (top..=bottom)
        .flat_map(|y| (left..=right).map(move |x| (x, y)))
        .filter(|&(x, y)| rgb(run, x, y) == colour)
        .count()
}

/// Whether the last frame drew `line`: a line wrapped in the square is drawn as several texts,
/// which read as the line once joined.
pub(super) fn says(run: &mut Run, line: &str) -> bool {
    run.watch_text();
    run.texts().join(" ").contains(line)
}

/// Invariant: With the scan sheet open, every frame the camera sends is the picture in the square, drawn as the camera's grey levels where they land, the newest frame replacing the one before; a frame in colour is drawn in colour; on the small panel and both wide windows.
/// Regression: The camera's frames were dropped on the way to the sheet, so the square stayed empty and nobody could aim a code at the camera.
/// Owner: app
#[test]
fn the_cameras_frames_are_the_picture_in_the_square() {
    for (w, h, dpi) in WINDOWS {
        let mut run = scanning(w, h, dpi);
        let square = square(&run);
        assert_eq!(
            sampled(&run, square),
            [GROUND; 2],
            "{w}x{h}: before a frame"
        );
        run.fixtures
            .camera_frame(FRAME.0, FRAME.1, &halves(DARK, LIGHT));
        run.settle();
        assert_eq!(
            sampled(&run, square),
            [[DARK; 3], [LIGHT; 3]],
            "{w}x{h}: the frame's two halves"
        );
        // The next frame is the picture now: what moved in front of the camera moves in the square.
        run.fixtures
            .camera_frame(FRAME.0, FRAME.1, &halves(LIGHT, DARK));
        run.settle();
        assert_eq!(
            sampled(&run, square),
            [[LIGHT; 3], [DARK; 3]],
            "{w}x{h}: the newer frame"
        );
        // A frame with chroma is drawn in colour: BT.601 red is luma 81, Cb 90, Cr 240.
        let (cw, ch) = (usize::from(FRAME.0) / 2, usize::from(FRAME.1) / 2);
        let chroma: Vec<u8> = (0..cw * ch).flat_map(|_| [90, 240]).collect();
        let luma = vec![81; usize::from(FRAME.0) * usize::from(FRAME.1)];
        run.fixtures
            .camera_picture(FRAME.0, FRAME.1, &luma, Some(&chroma));
        run.settle();
        let [r, g, b] = sampled(&run, square)[0];
        assert!(
            r > 200 && g < 60 && b < 60,
            "{w}x{h}: red, not grey: {r},{g},{b}"
        );
    }
}

/// Invariant: A frame comes only of the camera the scan runs: once Cancel puts the sheet away the picture is gone, and the sheet opened again shows no picture until a new frame comes; a frame sent while no camera runs is not drawn.
/// Regression: The last frame stayed held after the scan ended, and the next scan drew a picture of what the camera saw before.
/// Owner: app
#[test]
fn the_picture_is_gone_with_the_scan_and_does_not_come_back_with_the_next() {
    let mut run = scanning(1024, 600, 170);
    let square = square(&run);
    run.fixtures
        .camera_frame(FRAME.0, FRAME.1, &halves(DARK, LIGHT));
    run.settle();
    assert_eq!(sampled(&run, square)[0], [DARK; 3], "the picture is drawn");
    run.touch(&scan(faraday_scan::Press::Cancel));
    run.rest();
    assert!(!sheet_up(&run) && !run.fixtures.camera_running());
    // The camera is off: a late frame has no stream to come of.
    run.fixtures
        .camera_frame(FRAME.0, FRAME.1, &halves(DARK, LIGHT));
    run.settle();
    run.touch(&open_scan());
    run.rest();
    assert!(sheet_up(&run), "the sheet is open again");
    assert_eq!(
        sampled(&run, square),
        [GROUND; 2],
        "the earlier picture is not drawn"
    );
}

/// Invariant: A code the scanner sees is outlined over the picture and its brackets turn green once it reads, and both go ten frames after the scanner last saw it.
/// Regression: The viewfinder drew the camera's picture and nothing of what the scanner found, so the person could not tell a code in view from one the scanner had missed.
/// Owner: app
#[test]
fn a_code_the_scanner_saw_is_outlined_and_a_read_one_turns_the_brackets_green() {
    let mut run = scanning(1280, 800, 160);
    let square = square(&run);
    let frame = |run: &mut Run| {
        run.fixtures
            .camera_frame(FRAME.0, FRAME.1, &halves(DARK, DARK));
        run.settle();
    };
    frame(&mut run);
    let (left, top, right, bottom) = square;
    // The middle of the square: where the fixture's code stands, a third in from each side.
    let middle = (left + (right - left) / 4, top + (bottom - top) / 4);
    let inner = (
        middle.0,
        middle.1,
        right - (right - left) / 4,
        bottom - (bottom - top) / 4,
    );
    let plain = count(&run, inner, [DARK; 3]);
    assert_eq!(
        count(&run, square, READ),
        0,
        "no green before a code is read"
    );
    run.fixtures.camera_seen(false);
    run.settle();
    assert!(
        count(&run, inner, [DARK; 3]) < plain,
        "the outline is drawn over the picture"
    );
    assert_eq!(
        count(&run, square, READ),
        0,
        "found, not read: white brackets"
    );
    run.fixtures.camera_seen(true);
    run.settle();
    assert!(
        count(&run, square, READ) > 0,
        "a read code turns the brackets green"
    );
    for _ in 0..11 {
        frame(&mut run);
    }
    assert_eq!(count(&run, inner, [DARK; 3]), plain, "the outline went");
    assert_eq!(count(&run, square, READ), 0, "the green went");
}

/// Invariant: A camera that is refused, in use or not found says so in the square, one line each, and one that is not there or gives nothing the scan reads says there is none; the sheet keeps its Cancel and the camera's picture is not drawn.
/// Regression: Every failure of the camera read "Starting the camera" or one line for all of them, so the person could not tell a refused camera from one another app held.
/// Owner: app
#[test]
fn each_reason_the_camera_gives_none_is_said_in_the_square() {
    let cases = [
        (Failure::Refused, EN.scan_camera_refused),
        (Failure::InUse, EN.scan_camera_in_use),
        (Failure::NotFound, EN.scan_no_camera_found),
        (Failure::Unavailable, EN.event_no_camera),
        (Failure::Unsupported, EN.event_no_camera),
    ];
    for (why, line) in cases {
        for (w, h, dpi) in WINDOWS {
            let mut run = Run::start_cameras(w, h, dpi, &["Camera"]);
            run.paint();
            run.fixtures.camera_refuses(Some(why));
            open(&mut run);
            assert!(
                says(&mut run, line),
                "{why:?} at {w}x{h}: {:?}",
                run.texts()
            );
            assert!(sheet_up(&run), "{why:?}: Cancel is kept");
            assert!(!run.fixtures.camera_running(), "{why:?}: no stream runs");
        }
    }
}

/// Invariant: A camera that ends on its own while the picture is up takes the picture away and says why in the square; Cancel still puts the sheet away.
/// Regression: A camera pulled or taken mid-scan left its last frame drawn as if it were live.
/// Owner: app
#[test]
fn a_camera_that_ends_leaves_no_picture_and_says_why() {
    let mut run = scanning(1280, 800, 160);
    let square = square(&run);
    run.fixtures
        .camera_frame(FRAME.0, FRAME.1, &halves(DARK, LIGHT));
    run.settle();
    assert_eq!(sampled(&run, square)[0], [DARK; 3]);
    run.fixtures.camera_ended(Failure::InUse);
    run.settle();
    assert_eq!(sampled(&run, square), [GROUND; 2], "the picture is gone");
    assert!(says(&mut run, EN.scan_camera_in_use), "{:?}", run.texts());
    run.touch(&scan(faraday_scan::Press::Cancel));
    run.rest();
    assert!(!sheet_up(&run), "Cancel put the sheet away");
}

/// Invariant: The square says "Starting the camera" until the first frame, then "Hold the QR in front of the camera"; a camera that has sent no frame 9 seconds after the sheet opened says it sends no picture, and a frame that comes after takes that line away.
/// Regression: A camera that started and sent nothing left "Starting the camera" for ever, with no word that the camera was at fault.
/// Owner: app
#[test]
fn a_camera_that_sends_nothing_says_so_after_nine_seconds_and_a_frame_clears_it() {
    let mut run = scanning(1024, 600, 170);
    assert!(
        says(&mut run, EN.scan_starting_the_camera),
        "{:?}",
        run.texts()
    );
    run.fixtures.advance(7_000);
    run.settle();
    assert!(
        says(&mut run, EN.scan_starting_the_camera),
        "not yet: {:?}",
        run.texts()
    );
    run.fixtures.advance(2_000);
    run.settle();
    assert!(says(&mut run, EN.scan_no_picture), "{:?}", run.texts());
    assert!(sheet_up(&run), "Cancel is kept");
    run.fixtures
        .camera_frame(FRAME.0, FRAME.1, &halves(DARK, LIGHT));
    run.settle();
    assert!(says(&mut run, EN.scan_hold_the_code), "{:?}", run.texts());
    assert!(
        !run.texts().join(" ").contains(EN.scan_no_picture),
        "the line stayed: {:?}",
        run.texts()
    );
}
