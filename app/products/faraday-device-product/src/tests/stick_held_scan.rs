//! A stick put in while a scan's camera runs is held back, whatever stands over the scan: the
//! idle warning over a running scan does not make the camera count as off.

use faraday_decode::DecodePress;
use faraday_fixture_adapters::Scripted;
use faraday_port::storage::StickId;
use faraday_text::Text;

use super::decode_ways::{decode, open_decode};
use super::{AppPress, Kit, ORDINARY, Page, Press, Run, key_typed_on};

fn stick() -> StickId {
    StickId(Text::of("stick"))
}

/// The stick put in, or pulled, and the page at rest.
fn plug(run: &mut Run, put_in: bool) {
    run.fixtures.input(&[Scripted::Stick(stick(), put_in)]);
    run.settle();
    run.rest();
}

/// Invariant: With a key loaded, a scan's camera running and the idle warning standing over the scan, a stick put in opens neither Files nor the Lock sheet and the camera keeps running; the stick is taken once the scan is over.
/// Regression: The camera counted as off while the idle warning stood over the scan, so the process read clean and a stick put in was handed out with the camera running (main 2d97efcde).
/// Owner: app
#[test]
fn a_stick_put_in_under_the_idle_warning_over_a_scan_is_held_back() {
    let kit = Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    // The key is typed with the stick out: a field takes no key while one is in.
    plug(&mut run, false);
    let mut run = key_typed_on(run, ORDINARY);
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.fixtures.camera(&["Camera"]);
    open_decode(&mut run);
    run.touch(&decode(DecodePress::Scan));
    run.rest();
    assert!(run.fixtures.camera_running(), "the scan's camera is on");
    let scanning = run.sheets();
    // Left alone until the idle warning comes up over the scan.
    for _ in 0..90 {
        if run.sheets() > scanning {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    assert_eq!(run.sheets(), scanning + 1, "the idle warning came up");
    assert!(run.fixtures.camera_running(), "the scan still runs");
    let page = run.page();
    // Its Lock: the warning has none, and its Keep working is the sheet's Not now by press.
    let lock_sheet = |run: &Run| {
        run.draws_where(|p| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Power(
                    faraday_power::Press::Lock | faraday_power::Press::LockWithoutSealing
                )))
            )
        })
    };
    plug(&mut run, true);
    assert_eq!(run.page(), page, "the stick did not take the page");
    assert_eq!(run.sheets(), scanning + 1, "the warning stands");
    assert!(!lock_sheet(&run), "no Lock sheet: the camera runs");
    assert!(
        run.fixtures.camera_running(),
        "the camera was not turned off"
    );
    // The warning put away, then the scan: the stick asks for the lock now.
    run.input(faraday_port::event::Input::Back);
    run.rest();
    assert!(run.fixtures.camera_running() && !lock_sheet(&run));
    run.input(faraday_port::event::Input::Back);
    run.rest();
    assert!(!run.fixtures.camera_running(), "the scan is over");
    assert!(
        lock_sheet(&run),
        "the stick is taken: {} sheets",
        run.sheets()
    );
}
