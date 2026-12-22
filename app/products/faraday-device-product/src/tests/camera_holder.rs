//! A page's Scan, run whole by drawn presses and the fixture's camera: the scan sheet comes up,
//! the camera comes on, what it reads reaches the page through the one holder, and every way out
//! turns it off (`docs/spec/06-roots.md` §6.2, the camera's holder).

use faraday_decode::DecodePress;
use faraday_fixture_adapters::Scripted;
use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::decode_ways::{TALL, decode, open_decode, with_inbox};
use super::{AppPress, Kit, Press, Run, with_the_key_loaded};

/// A PSBT of an unsigned payment, as its base64 text (`tools/vectors/psbt/`).
const PSBT: &str = include_str!("../../../../../tools/vectors/psbt/bump-core-original.psbt");

/// The scan sheet's own control `p`.
pub(super) fn scan(p: faraday_scan::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Scan(p)))
}

/// Whether the scan sheet stands: its Cancel is drawn on the top layer.
fn sheet_up(run: &Run) -> bool {
    run.draws_where(|p| *p == scan(faraday_scan::Press::Cancel))
}

/// Decode's anchor, as the page shown.
fn decode_page() -> (&'static str, u32) {
    let page = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Decode,
    ));
    (page.scope, page.n)
}

/// Decode, reached from Home's Check place, with its Scan pressed where its page draws it.
pub(super) fn decode_scanning(run: &mut Run) {
    open_decode(run);
    run.touch(&decode(DecodePress::Scan));
    run.rest();
}

/// Invariant: Decode's Scan brings the scan sheet up and turns the camera on, a PSBT the camera reads reaches Decode, and the sheet goes with the camera off.
/// Regression: Every page's Scan opened a scan nobody drew and no camera came on, so nothing could be scanned on the device.
/// Owner: app
#[test]
fn a_pages_scan_opens_the_sheet_and_what_the_camera_reads_reaches_the_page() {
    let mut run = with_inbox(TALL, &[]);
    run.fixtures.camera(&["Camera"]);
    decode_scanning(&mut run);
    assert!(sheet_up(&run), "the scan sheet stands");
    assert!(run.fixtures.camera_running(), "the camera is on");
    run.fixtures.camera_code(PSBT.trim().as_bytes());
    run.settle();
    run.rest();
    run.watch_text();
    assert!(!sheet_up(&run), "the sheet went");
    assert!(!run.fixtures.camera_running(), "the camera is off");
    assert_eq!(run.page(), decode_page());
    assert!(
        run.texts()
            .iter()
            .any(|t| t.contains(EN.decode_load_a_wallet)),
        "Decode took the PSBT apart: {:?}",
        run.texts()
    );
}

/// Invariant: Cancel, Back and Escape over the scan sheet each end the scan with the camera off, and Decode stays.
/// Regression: The scan sheet recorded no way out, so Back and Escape passed it by and the camera ran on under the page.
/// Owner: app
#[test]
fn cancel_back_and_escape_end_the_scan_with_the_camera_off() {
    let ways: [&dyn Fn(&mut Run); 3] = [
        &|run| run.touch(&scan(faraday_scan::Press::Cancel)),
        &|run| run.input(Input::Back),
        &|run| run.input(Input::Key(Key::Escape)),
    ];
    for (i, way) in ways.iter().enumerate() {
        let mut run = Run::start();
        run.fixtures.camera(&["Camera"]);
        decode_scanning(&mut run);
        assert!(sheet_up(&run) && run.fixtures.camera_running(), "way {i}");
        way(&mut run);
        run.rest();
        assert!(!sheet_up(&run), "way {i}: the sheet stands");
        assert!(
            !run.fixtures.camera_running(),
            "way {i}: the camera runs on"
        );
        assert_eq!(run.page(), decode_page(), "way {i}: Decode left");
    }
}

/// Invariant: A stick put in while the camera is on opens no Files and the scan sheet stands; once Cancel turns the camera off, Files opens on the stick.
/// Regression: Nothing told the stick visit a scan's camera was on, so a stick put in during a scan took the person to Files over the scanner.
/// Owner: app
#[test]
fn a_stick_put_in_while_the_camera_is_on_waits_until_it_is_off() {
    let kit = Kit::with_an_empty_stick();
    let id = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    let stick = |run: &mut Run, inn: bool| {
        run.fixtures.input(&[Scripted::Stick(id.clone(), inn)]);
        run.settle();
        run.rest();
    };
    // The kit's stick is in at the start: out, and Home shown.
    stick(&mut run, false);
    run.touch(&Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.fixtures.camera(&["Camera"]);
    decode_scanning(&mut run);
    assert!(run.fixtures.camera_running());
    stick(&mut run, true);
    assert_eq!(run.page(), decode_page(), "Files opened over the camera");
    assert!(sheet_up(&run), "the scan sheet went");
    run.touch(&scan(faraday_scan::Press::Cancel));
    run.rest();
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(
        run.page(),
        (files.scope, files.n),
        "Files opens once the camera is off"
    );
}

/// Invariant: With no camera, the scan sheet says there is none and keeps Cancel, and a stick put in then is not held back: Files opens on it.
/// Regression: A camera that did not start left the sheet saying it was starting the camera, and the stick waited for a camera that never came on.
/// Owner: app
#[test]
fn with_no_camera_the_sheet_says_so_and_a_stick_is_not_held_back() {
    let kit = Kit::with_an_empty_stick();
    let id = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    let stick = |run: &mut Run, inn: bool| {
        run.fixtures.input(&[Scripted::Stick(id.clone(), inn)]);
        run.settle();
        run.rest();
    };
    stick(&mut run, false);
    run.touch(&Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    ))));
    decode_scanning(&mut run);
    run.watch_text();
    assert!(sheet_up(&run), "Cancel is kept");
    assert!(
        run.texts().iter().any(|t| t.contains(EN.event_no_camera)),
        "{:?}",
        run.texts()
    );
    stick(&mut run, true);
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(
        run.page(),
        (files.scope, files.n),
        "the stick was held back"
    );
}

/// Invariant: An idle lock while the scan's camera is on turns the camera off, and no scan sheet stands after it.
/// Regression: A lock left the camera running for a scan the lock had dropped, its sheet and picture still up (main 380acde80).
/// Owner: app
#[test]
fn a_lock_while_the_camera_is_on_turns_it_off() {
    let mut run = with_the_key_loaded();
    run.touch(&Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.fixtures.camera(&["Camera"]);
    decode_scanning(&mut run);
    assert!(run.fixtures.camera_running());
    run.fixtures.advance(1_000);
    run.settle();
    run.fixtures.advance(31 * 60_000);
    run.settle();
    assert!(run.fixtures.kept().is_some(), "the idle lock went ahead");
    assert!(!run.fixtures.camera_running(), "the camera runs on");
    assert!(!sheet_up(&run), "a scan sheet stands");
}

/// Invariant: On the small panel the scan sheet stands whole: its Cancel is drawn inside the screen.
/// Regression: The scan sheet was drawn as a page body with no way out, its foot below the panel's edge.
/// Owner: app
#[test]
fn on_the_small_panel_the_scan_sheet_fits_with_its_cancel() {
    let mut run = Run::start();
    run.fixtures.camera(&["Camera"]);
    decode_scanning(&mut run);
    let cancel = scan(faraday_scan::Press::Cancel);
    let top = run.runtime.hits().iter().map(|h| h.layer).max();
    let hit = run
        .runtime
        .hits()
        .iter()
        .find(|h| Some(h.layer) == top && h.press == cancel)
        .map(|h| h.rect)
        .expect("Cancel is drawn on the sheet");
    let (x, y, w, h) = (hit.x, hit.y, hit.w, hit.h);
    assert!(x >= 0 && y >= 0, "Cancel at {x},{y}");
    assert!(x + w <= 480 && y + h <= 640, "Cancel at {x},{y} {w}x{h}");
}
