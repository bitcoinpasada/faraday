//! The Pi's Home on its 480 by 640 panel, and the phone-size window's, by drawn presses: its
//! places are rows a person reaches one by one, each name whole, and Scan floats at the foot and
//! opens the camera, over no row and no button (`docs/LAYOUT.md` §4, §15).

use faraday_home::{Place, Press as H};
use faraday_port::event::Input;
use faraday_strings::EN;

use super::{AppPress, Press, Run, Scripted, home_press};

/// The Pi's panel, and a phone's: the two windows whose Home floats Scan.
const WINDOWS: [(u16, u16, u16); 2] = [(480, 640, 286), (1080, 2400, 420)];

/// Home's page, as the runtime names the page it stands on.
fn home_page() -> (&'static str, u32) {
    let a = faraday_device::anchor(faraday_device::Page::Home);
    (a.scope, a.n)
}

/// Scrolls the page to its end by the wheel, as a person scrolls to the foot.
fn scroll_to_the_end(run: &mut Run) {
    let at = faraday_port::values::Point { x: 100, y: 200 };
    for _ in 0..40 {
        run.input(Input::Wheel { at, dx: 0, dy: 120 });
    }
    // What glides has got there.
    run.rest();
}

/// A touch on the control whose press is `press`, three quarters of its width along and in its
/// own height: toward the right, where Scan floats.
fn touch_toward_the_right(run: &mut Run, press: &Press) {
    let hit = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.press == *press)
        .map(|h| (h.rect.x + h.rect.w * 3 / 4, h.rect.y + h.rect.h / 2))
        .expect("the control is drawn");
    let at = faraday_port::values::Point { x: hit.0, y: hit.1 };
    run.fixtures.input(&[Scripted::Touch(at)]);
    run.settle();
}

/// Invariant: Each place on the Pi's Home opens by its row, Settings the last of them, and a press toward the right of the places' last row, at the end of the page, opens that row and not the Scan floating there.
/// Regression: The Pi's places were a grid of small tiles, and a floating button drawn over the last rows would take the press of the row under it.
/// Owner: app
#[test]
fn each_place_on_the_pis_home_opens_by_its_row() {
    for place in [
        Place::Wallets,
        Place::Check,
        Place::Files,
        Place::Vaults,
        Place::Tools,
        Place::Settings,
    ] {
        let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
        let home = home_page();
        assert_eq!(run.page(), home, "the device starts on Home");
        run.touch(&home_press(H::Place(place)));
        assert_ne!(run.page(), home, "{place:?}: its row opened its page");
    }
    // The last row, pressed toward its right with the page scrolled to the end: Scan floats at
    // the right and must leave it.
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    scroll_to_the_end(&mut run);
    touch_toward_the_right(&mut run, &home_press(H::Place(Place::Settings)));
    assert_ne!(run.page(), home_page(), "the press opened Settings");
    assert!(!run.fixtures.camera_running(), "Scan did not take it");
}

/// Invariant: The Pi's Home draws each place's name whole, in one line of its own: no name is broken inside a word.
/// Regression: The Pi's tiles stood two to a row, too narrow for their names, which broke into "Walle" and "ts".
/// Owner: app
#[test]
fn the_pis_places_are_named_whole() {
    let mut run = Run::start_at(480, 640, 286);
    run.watch_text();
    // The first screenful and the last: the places are a list longer than the panel.
    let mut drawn = run.texts();
    scroll_to_the_end(&mut run);
    drawn.extend(run.texts());
    for name in [
        EN.compact_wallets,
        EN.compact_check,
        EN.compact_files,
        EN.compact_vaults,
        EN.compact_tools,
        EN.compact_guide,
        EN.compact_settings,
    ] {
        assert!(
            drawn.iter().any(|line| line == name),
            "{name} is drawn whole: {drawn:?}"
        );
    }
}

/// Invariant: Scan floats on the Pi's Home and the phone's, and a press on it turns the camera on; with the Pi's page scrolled to its end the foot's Power off, pressed toward the right, is still its own.
/// Regression: The floating Scan was specified and not drawn, so the Pi's Home could not open the scanner; or drawn over the foot's button, so its press was taken (main 216bab656).
/// Owner: app
#[test]
fn scan_floats_on_the_pis_home_and_the_phones_and_opens_the_camera() {
    for (w, h, dpi) in WINDOWS {
        let mut run = Run::start_cameras(w, h, dpi, &["Camera"]);
        assert!(
            run.draws_where(|p| *p == home_press(H::Scan)),
            "{w}x{h}: Scan is drawn"
        );
        run.touch(&home_press(H::Scan));
        assert!(run.fixtures.camera_running(), "{w}x{h}: the camera is on");
    }
    // The Pi's foot, Power off, stays its own at the end of the page.
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    scroll_to_the_end(&mut run);
    assert!(
        run.draws_where(|p| *p == home_press(H::PowerOff)),
        "Power off is drawn at the page's end"
    );
    touch_toward_the_right(&mut run, &home_press(H::PowerOff));
    assert!(!run.fixtures.camera_running(), "Scan took the press");
    assert_eq!(run.sheets(), 1, "the Power sheet is up");
}

/// Invariant: With no camera listed the Pi's Home draws no Scan, as the navigation's Scan stands only while a camera is listed.
/// Regression: A floating Scan drawn with no camera opens a sheet that can read nothing.
/// Owner: app
#[test]
fn scan_is_not_drawn_where_no_camera_is_listed() {
    let run = Run::start_at(480, 640, 286);
    assert!(!run.draws_where(|p| *p == home_press(H::Scan)));
}

/// Invariant: On the window with a rail Scan does not float on Home: it stands in the navigation.
/// Regression: The floating Scan drawn on every window doubles the rail's.
/// Owner: app
#[test]
fn scan_does_not_float_where_the_navigation_has_it() {
    let run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    assert!(!run.draws_where(|p| *p == home_press(H::Scan)));
    assert!(run.draws_where(|p| matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::OpenScan))
    )));
}
