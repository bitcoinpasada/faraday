//! The Demo's host drawn round the app (DESKTOP-HOST §4, §5): its menus close the ways a person
//! closes one, a tall menu scrolls under a finger, and the app's frame is edged by the keyboard's
//! focus and by a file dragged over the window.

use faraday_port::Adapters;
use faraday_port::event::{Event, HostFact, Input, TouchPhase};
use faraday_port::values::Point;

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
