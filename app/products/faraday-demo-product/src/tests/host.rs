//! The Demo's host drawn round the app (DESKTOP-HOST §4, §5): its menus close the ways a person
//! closes one, a tall menu scrolls under a finger, and the app's frame is edged by the keyboard's
//! focus and by a file dragged over the window.

use faraday_port::Adapters;
use faraday_port::event::{Event, HostFact, Input, TouchPhase};
use faraday_port::values::Point;
use faraday_present::Pressed as _;

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_runtime::{Runtime, Workers};

use super::{NoWake, Press, Run, strip};
use crate::{Demo, DemoOptions};

fn menu(of: faraday_strip::Menu) -> Press {
    strip(faraday_strip::Press::Menu(of))
}

fn size(chosen: Option<(u16, u16)>) -> Press {
    strip(faraday_strip::Press::Size(chosen))
}

/// The Demo's runtime on a display `width` by `height` dp at 160 dpi.
fn start_sized(width: u16, height: u16) -> Run {
    let mut fixtures = Fixtures::demo(Path::new(""));
    fixtures.display_of(width, height, 160);
    let demo = Demo::new(DemoOptions {
        text: None,
        transfer: false,
    });
    let runtime = Runtime::new(demo, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
    };
    run.settle();
    run
}

/// The runtime told `event`, its effects carried and the frame drawn.
fn send(run: &mut Run, event: Event) {
    for effect in run.runtime.event(event) {
        run.fixtures.carry(effect);
    }
    run.settle();
}

/// Lets `ms` go by, a frame at the end.
fn wait(run: &mut Run, ms: u64) {
    run.fixtures.advance(ms);
    run.settle();
}

fn touch_at(run: &mut Run, at: Point, phase: TouchPhase) {
    send(run, Event::Input(Input::Touch { at, phase }));
}

/// Invariant: A strip menu closes by Escape, and by a press outside it that does nothing else; each leaves the page where it was and the menu's rows gone once it has faded out.
/// Regression: Escape leaves the menu open, or a press outside it presses what is under it, or the closed menu's rows keep taking presses.
/// Owner: app
#[test]
fn a_strip_menu_closes_by_escape_and_by_a_press_outside() {
    let mut run = Run::start();
    let home = run.page();
    run.touch(&menu(faraday_strip::Menu::Size));
    assert!(run.on_screen(&size(None)), "the Size menu's rows are drawn");
    send(
        &mut run,
        Event::Input(Input::Key(faraday_port::event::Key::Escape)),
    );
    wait(&mut run, 300);
    assert!(!run.on_screen(&size(None)), "Escape closed it");
    assert_eq!(run.page(), home);
    // A press outside it, on a control of the page that would otherwise act.
    run.touch(&menu(faraday_strip::Menu::Size));
    let under = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.layer == 0 && matches!(h.press, Press::App(faraday_online::Press::Open(_))))
        .map(|h| h.press.clone())
        .expect("the page has a control");
    run.touch(&under);
    wait(&mut run, 300);
    assert!(!run.on_screen(&size(None)), "the press outside closed it");
    assert_eq!(run.page(), home, "and did nothing else");
}

/// Invariant: A menu taller than the room above the strip scrolls its rows under a finger dragged along them, and the drag presses nothing.
/// Regression: A long menu's last rows are out of reach, or a drag on a row chooses it.
/// Owner: app
#[test]
fn a_tall_menu_scrolls_under_a_finger_and_the_drag_presses_nothing() {
    let mut run = start_sized(1024, 420);
    run.touch(&menu(faraday_strip::Menu::Size));
    wait(&mut run, 300);
    let row = |run: &Run| {
        run.runtime
            .hits()
            .iter()
            .find(|h| h.press == size(None) && h.layer > 0)
            .map(|h| h.rect)
    };
    let home = run.page();
    let before = row(&run).expect("the window's own size is the first row");
    let at = Point {
        x: before.x + before.w / 2,
        y: before.y + before.h / 2,
    };
    touch_at(&mut run, at, TouchPhase::Down);
    for step in 1..=10 {
        let to = Point {
            x: at.x,
            y: at.y - 12 * step,
        };
        touch_at(&mut run, to, TouchPhase::Move);
    }
    touch_at(
        &mut run,
        Point {
            x: at.x,
            y: at.y - 120,
        },
        TouchPhase::Up,
    );
    // The first row has gone up out of the view; no row was chosen, so the menu is still open.
    assert!(
        row(&run).is_none_or(|after| after.y < before.y),
        "the rows moved up under the finger"
    );
    assert!(
        run.runtime
            .hits()
            .iter()
            .any(|h| h.layer > 0 && h.press == menu(faraday_strip::Menu::Size)),
        "the drag chose nothing: the menu stays open"
    );
    assert_eq!(run.page(), home);
}

/// Invariant: The frame's edge changes with the window's keyboard: it is drawn again when the window loses the keyboard and as it was when it has it back.
/// Regression: The window's focus never reaches the host, so the border never says where the keys go.
/// Owner: app
#[test]
fn the_focus_border_follows_the_windows_keyboard() {
    let mut run = Run::start();
    wait(&mut run, 400);
    let focused = run.last.clone();
    send(&mut run, Event::Input(Input::Focus(false)));
    wait(&mut run, 400);
    assert_ne!(
        run.last, focused,
        "the border is quiet while another window has the keys"
    );
    send(&mut run, Event::Input(Input::Focus(true)));
    wait(&mut run, 400);
    assert_eq!(run.last, focused, "and as it was once the keys are back");
}

/// Invariant: A file dragged over the window edges the app's frame, and the edge goes when the file leaves.
/// Regression: The window's drag never reaches the host, or its edge stays after the file has gone.
/// Owner: app
#[test]
fn a_file_dragged_over_the_window_edges_the_frame() {
    let mut run = Run::start();
    wait(&mut run, 400);
    let plain = run.last.clone();
    send(&mut run, Event::Host(HostFact::Hovered(true)));
    assert_ne!(run.last, plain, "the drop edge is drawn");
    send(&mut run, Event::Host(HostFact::Hovered(false)));
    assert_eq!(run.last, plain, "and gone with the file");
}

/// The app's own presses (not the strip's) on the screen, as the window shows them.
fn app_hits(run: &Run) -> Vec<(i32, i32, i32, i32)> {
    run.runtime
        .hits()
        .iter()
        .filter(|h| !matches!(h.press, Press::App(faraday_online::Press::Strip(_))))
        .map(|h| (h.rect.x, h.rect.y, h.rect.w, h.rect.h))
        .collect()
}

/// The strip's own presses on the screen, as the window shows them.
fn strip_hits(run: &Run) -> Vec<(i32, i32, i32, i32)> {
    run.runtime
        .hits()
        .iter()
        .filter(|h| matches!(h.press, Press::App(faraday_online::Press::Strip(_))))
        .map(|h| (h.rect.x, h.rect.y, h.rect.w, h.rect.h))
        .collect()
}

/// Where the app's presses stand: the left and right edges and the top and the foot.
fn spread(rects: &[(i32, i32, i32, i32)]) -> (i32, i32, i32, i32) {
    (
        rects.iter().map(|r| r.0).min().unwrap_or(0),
        rects.iter().map(|r| r.0 + r.2).max().unwrap_or(0),
        rects.iter().map(|r| r.1).min().unwrap_or(0),
        rects.iter().map(|r| r.1 + r.3).max().unwrap_or(0),
    )
}

/// Chooses the Size menu's `chosen`, the motion after it run to its end.
fn choose_size(run: &mut Run, chosen: Option<(u16, u16)>) {
    run.touch(&menu(faraday_strip::Menu::Size));
    wait(run, 300);
    run.touch(&size(chosen));
    wait(run, 300);
}

/// Invariant: Choosing a device's size from the Size menu on a bigger window draws the app at that size, centred above the strip in the window's own pixels, with the strip across the window's foot at the window's width; This window puts the app back to the window's whole space, and the window's picture is the window's size throughout.
/// Regression: The Size menu's choice reached the window and nothing drew it, so every size looked as This window did; or the app was laid out at the window's size and cut, or the strip was drawn at the frame's width.
/// Owner: app
#[test]
fn a_size_chosen_draws_the_app_at_that_size_above_the_strip() {
    let mut run = start_sized(1280, 800);
    let whole = spread(&app_hits(&run));
    assert!(
        whole.1 - whole.0 > 700,
        "This window lays the app out across the window: {whole:?}"
    );
    choose_size(&mut run, Some((268, 358)));
    assert_eq!(
        run.last.len(),
        1280 * 800 * 4,
        "the window's picture stays the window's size"
    );
    let (left, right, top, foot) = spread(&app_hits(&run));
    // 268 x 358 dp at 160 dpi is 268 x 358 pixels, centred in the room above the 64 px strip.
    assert!(
        left >= 505 && right <= 506 + 268 + 1,
        "the app is laid out 268 wide, centred: {left}..{right}"
    );
    assert!(
        top >= 188 && foot <= 189 + 358 + 1,
        "the app is laid out 358 tall, centred above the strip: {top}..{foot}"
    );
    let strip = spread(&strip_hits(&run));
    assert!(
        strip.2 >= 800 - 64,
        "the strip stands along the window's foot: {strip:?}"
    );
    assert!(
        strip.1 - strip.0 > 268,
        "and holds the window's width, not the frame's: {strip:?}"
    );
    choose_size(&mut run, None);
    let back = spread(&app_hits(&run));
    assert_eq!(
        back, whole,
        "This window gives the app the whole space back"
    );
}

/// What the screen's controls are, by kind, in drawing order: changes with the page.
fn kinds(run: &Run) -> Vec<&'static str> {
    run.runtime.hits().iter().map(|h| h.press.kind()).collect()
}

/// Invariant: A press inside the previewed frame reaches the app's control under it, a press in the host's space round the frame does nothing, and a press begun in the frame and let go outside it does nothing.
/// Regression: The pointer reached the app in the window's pixels, so a press meant for one control landed on another or on none, or the space round the frame took a press.
/// Owner: app
#[test]
fn a_press_in_the_previewed_frame_reaches_the_app_and_one_outside_does_nothing() {
    let mut run = start_sized(1280, 800);
    choose_size(&mut run, Some((268, 358)));
    let home = kinds(&run);
    // A press in the host's space, where the frame is not.
    for at in [Point { x: 20, y: 20 }, Point { x: 1260, y: 300 }] {
        touch_at(&mut run, at, TouchPhase::Down);
        touch_at(&mut run, at, TouchPhase::Up);
    }
    wait(&mut run, 300);
    assert_eq!(
        kinds(&run),
        home,
        "the space round the frame presses nothing"
    );
    // A press begun on the app's control and let go in the space round the frame: a drag over
    // a page of rows scrolls it and opens nothing.
    let page = run.page();
    let place = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.layer == 0 && h.press.kind() == "faraday-home.Place")
        .map(|h| h.rect)
        .expect("Home has a place to go to");
    let centre = Point {
        x: place.x + place.w / 2,
        y: place.y + place.h / 2,
    };
    touch_at(&mut run, centre, TouchPhase::Down);
    touch_at(&mut run, Point { x: 20, y: 20 }, TouchPhase::Move);
    touch_at(&mut run, Point { x: 20, y: 20 }, TouchPhase::Up);
    wait(&mut run, 300);
    assert_eq!(
        run.page(),
        page,
        "a press let go outside the frame opens nothing"
    );
    // A press on a control as drawn in the window goes to it.
    let place = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.layer == 0 && h.press.kind() == "faraday-home.Place")
        .map(|h| h.press.clone())
        .expect("Home still has a place to go to");
    run.touch(&place);
    wait(&mut run, 400);
    assert_ne!(
        run.page(),
        page,
        "the press inside the frame reached the app"
    );
}

/// Invariant: Resizing the window moves the previewed frame to the window's middle and the app keeps its size; a lock that starts the app again keeps the size chosen.
/// Regression: The frame stayed where it was or was laid out again at the window's size when the window changed, or a lock put the app back to This window while the strip still said the chosen size.
/// Owner: app
#[test]
fn a_resize_and_a_lock_keep_the_size_chosen() {
    let mut run = start_sized(1280, 800);
    choose_size(&mut run, Some((964, 565)));
    let (left, right, ..) = spread(&app_hits(&run));
    assert!(
        left >= 157 && right <= 158 + 964 + 1,
        "the 7-inch panel stands in the middle of 1280: {left}..{right}"
    );
    run.fixtures.resize(1100, 700, 160);
    run.settle();
    wait(&mut run, 100);
    let moved = spread(&app_hits(&run));
    assert_eq!(moved.1 - moved.0, right - left, "the app keeps its size");
    assert!(
        moved.0 >= 67 && moved.1 <= 68 + 964 + 1,
        "the frame stands in the middle of the new width: {moved:?}"
    );
    // The lock a mode change asks for starts the app again in the same window.
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Settings(faraday_settings::Page::Settings),
    )));
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    wait(&mut run, 400);
    run.touch(&Press::App(faraday_online::Press::Device(
        faraday_device::Press::Power(faraday_power::Press::Lock),
    )));
    for _ in 0..10 {
        wait(&mut run, 100);
    }
    assert_eq!(
        spread(&app_hits(&run)),
        moved,
        "the app after the lock stands at the size chosen, where it stood"
    );
}

/// Invariant: A size taller than the room above the strip is drawn scaled down to fit and centred, its controls where they are drawn, and a press on one reaches the app; the strip still holds the window's width.
/// Regression: A frame bigger than the window ran off its foot or its edge, or was cut, or the scaled frame's controls took presses where they were not drawn.
/// Owner: app
#[test]
fn a_size_too_big_for_the_window_is_scaled_down_and_still_pressed() {
    let mut run = start_sized(1280, 800);
    choose_size(&mut run, Some((400, 800)));
    let home = kinds(&run);
    // 400 x 800 does not fit the 684 px left above the strip and its margins: 342 x 684.
    let (left, right, top, foot) = spread(&app_hits(&run));
    assert!(
        left >= 468 && right <= 469 + 342 + 1,
        "the app is scaled to 342 wide, centred: {left}..{right}"
    );
    assert!(
        top >= 0 && foot <= 684 + 26 + 1,
        "and 684 tall above the strip: {top}..{foot}"
    );
    let place = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.layer == 0 && h.press.kind() == "faraday-home.Place")
        .map(|h| h.press.clone())
        .expect("Home has a place to go to");
    run.touch(&place);
    wait(&mut run, 400);
    assert_ne!(
        kinds(&run),
        home,
        "a press on the scaled frame reached the app"
    );
}

/// Invariant: The Size menu names each size with the resolution in pixels of the screen it stands for, This window with the window's own, and the Size button names the one chosen the same way.
/// Regression: The menu's rows gave a name alone, so a person could not tell a 7-inch panel from a 10-inch one (the owner, 2026-12-10).
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the host drew"
)]
fn the_size_menu_names_each_size_with_its_resolution() {
    let mut run = start_sized(1280, 900);
    run.runtime.record_ink(true);
    run.touch(&menu(faraday_strip::Menu::Size));
    wait(&mut run, 300);
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    for row in [
        "This window · 1280 × 900",
        "Pi panel · 480 × 640",
        "7-inch panel · 1024 × 600",
        "7-inch panel, portrait · 600 × 1024",
        "10-inch panel · 1280 × 800",
        "Desktop window · 1280 × 800",
        "Full monitor · 1920 × 1080",
    ] {
        assert!(texts.iter().any(|t| t == row), "{row} is a row: {texts:?}");
    }
    run.touch(&size(Some((268, 358))));
    wait(&mut run, 300);
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(
        texts.iter().any(|t| t == "Size · Pi panel · 480 × 640"),
        "the button names the size chosen: {texts:?}"
    );
    // The window's own resolution stays the window's while a size is previewed.
    run.touch(&menu(faraday_strip::Menu::Size));
    wait(&mut run, 300);
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(
        texts.iter().any(|t| t == "This window · 1280 × 900"),
        "This window keeps its own pixels: {texts:?}"
    );
}
