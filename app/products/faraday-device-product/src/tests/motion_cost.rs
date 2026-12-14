//! What a person does that only moves (a pointer over the page, a wheel turned, a drag) sends no
//! message to any feature, so nothing costly can be worked out for it (07 §7.3, SPEED §1).
//! A message is a log line the runtime writes for a dispatch; port traffic (an input, the time)
//! has no `.` in its kind.

use faraday_home::Place;
use faraday_port::event::Input;
use faraday_port::values::Point;

use super::{AppPress, Page, Press, Run, has};

/// The messages the runtime has dispatched since its log was turned on, by kind.
fn messages(run: &Run) -> Vec<String> {
    run.runtime
        .log_lines()
        .filter(|line| line.kind.contains('.'))
        .map(|line| line.kind.clone())
        .collect()
}

/// A menu page, opened as a person opens it: the navigation's destination where it is drawn, else
/// Home's place button.
fn open_place(run: &mut Run, place: Place) {
    let page = match place {
        Place::Wallets => Page::Device(faraday_device::Page::WALLETS),
        Place::Check => Page::Device(faraday_device::Page::CHECK),
        Place::Tools => Page::Device(faraday_device::Page::TOOLS),
        _ => Page::Settings(faraday_settings::Page::Settings),
    };
    let destination = Press::App(AppPress::Open(page));
    if has(run, &destination) {
        run.touch(&destination);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(place),
        ))));
    }
    run.rest();
}

/// The pointer swept over the whole window, a wheel turned down and up over the middle, and a drag
/// down and up: after each the log holds no message. The input is real: the frame after moves.
fn move_over(run: &mut Run, what: &str) {
    // The session has its randomness, as on the device, and what still moves from the last
    // press has ended: the log then holds what the person's input caused.
    super::at_rest::with_randomness(run);
    run.runtime.log(true);
    let (w, h) = (i32::from(run.size.0), i32::from(run.size.1));
    for step in 1..10 {
        let at = Point {
            x: w * step / 10,
            y: h * (10 - step) / 10,
        };
        run.input(Input::Hover(Some(at)));
    }
    let middle = Point { x: w / 2, y: h / 2 };
    run.input(Input::Hover(Some(middle)));
    for dy in [60, 60, -60, -60] {
        run.input(Input::Wheel {
            at: middle,
            dx: 0,
            dy,
        });
    }
    for dy in [-50, 50] {
        run.input(Input::Scroll {
            at: middle,
            dx: 0,
            dy,
        });
        run.input(Input::ScrollEnd { at: middle });
    }
    run.input(Input::Hover(None));
    assert!(
        run.runtime.log_lines().any(|line| line.kind == "Input"),
        "{what}: the input reached the runtime"
    );
    assert_eq!(
        messages(run),
        Vec::<String>::new(),
        "{what}: a pointer move, a wheel turn or a drag sent a message"
    );
    run.runtime.log(false);
}

/// Invariant: A pointer swept over the window, a wheel turned and a drag over each menu page (Home, Check, Wallets, Tools, Settings), on the small panel and on a desktop window, send no message to any feature, so no costly work can be worked out for them.
/// Regression: A laid fact or an action sent on each scroll or hover made every pointer move dispatch a message and draw a frame with the work of its update.
/// Owner: app
#[test]
fn a_pointer_a_wheel_and_a_drag_over_a_menu_page_send_no_message() {
    for size in [(480, 640, 286), (1366, 768, 96)] {
        for place in [Place::Wallets, Place::Check, Place::Tools, Place::Settings] {
            let mut run = Run::start_at(size.0, size.1, size.2);
            open_place(&mut run, place);
            move_over(&mut run, &format!("{place:?} at {size:?}"));
        }
        let mut run = Run::start_at(size.0, size.1, size.2);
        move_over(&mut run, &format!("Home at {size:?}"));
    }
}

/// Invariant: The same over a step flow at its heaviest step (Make a new wallet with the key's words chosen and rolls typed), a vault's open contents and the codes screen sends no message.
/// Regression: A step that worked out what it shows kept asking for it as the page moved.
/// Owner: app
#[test]
fn a_pointer_a_wheel_and_a_drag_over_a_flow_and_a_vault_send_no_message() {
    let mut run = super::a_key_on_the_card_with_rolls_typed();
    move_over(&mut run, "Make a new wallet, rolls typed");
    let mut run = super::with_the_vault_loaded();
    move_over(&mut run, "a vault open");
    let mut run = super::codes::at_the_codes(480, 640, 286);
    move_over(&mut run, "the codes");
}
