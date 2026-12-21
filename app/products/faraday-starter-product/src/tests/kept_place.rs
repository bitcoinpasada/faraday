//! A Start page that changes in place (`docs/STARTER.md` §3.1d): a touch on the same spot after
//! the change meets what was kept there.

use faraday_fixture_adapters::Scripted;
use faraday_port::Text;
use faraday_port::event::SystemFact;
use faraday_port::system::{BitLockerStep, Os, Protection, Reason};
use faraday_port::values::Point;
use faraday_starter_start::Press as Start;

use super::bitlocker::drive;
use super::let_through::{home, open_start, ready_to_restart, start};
use super::{Press, Run};

/// The Start page of a Windows computer with BitLocker on and another encryption product, on a
/// small window that it does not fit.
fn start_page() -> Run {
    let mut run = Run::start_at(400, 520, 160);
    run.fixtures.bitlocker_is(drive(Protection::On, None));
    ready_to_restart(&mut run, Os::Windows);
    run.tell(SystemFact::OtherEncryption(Some(Text::of("VeraCrypt"))));
    let card = home(faraday_starter_home::Press::Item(
        faraday_starter_home::Item::Start,
    ));
    for _ in 0..20 {
        if run.on_screen_where(&card) {
            break;
        }
        wheel(&mut run, 80);
    }
    open_start(&mut run);
    run
}

/// Turns the wheel `dy` pixels down the page and lets the glide end.
fn wheel(run: &mut Run, dy: i16) {
    let over = Point { x: 200, y: 300 };
    run.fixtures.input(&[Scripted::Wheel(over, dy)]);
    run.settle();
    for _ in 0..40 {
        run.fixtures.input(&[Scripted::Wait(16)]);
        run.settle();
    }
}

/// Touches the screen at `at`, whatever stands there.
fn touch(run: &mut Run, at: Point) {
    run.fixtures.input(&[Scripted::Touch(at)]);
    run.settle();
}

/// The middle of the control that sends a press `is`, where it is in the window.
fn spot(run: &Run, is: impl Fn(&Press) -> bool) -> Option<Point> {
    let hit = run.runtime.hits().iter().find(|h| is(&h.press))?;
    Some(Point {
        x: hit.rect.x + hit.rect.w / 2,
        y: hit.rect.y + hit.rect.h / 2,
    })
}

/// The Start page scrolled until Suspend is well inside it, Suspend touched there, and where.
fn suspend_touched() -> (Run, Point) {
    let mut run = start_page();
    for _ in 0..40 {
        match spot(&run, start(Start::Suspend)) {
            Some(at) if (120..280).contains(&at.y) => break,
            _ => wheel(&mut run, 40),
        }
    }
    let at = spot(&run, start(Start::Suspend)).expect("Suspend in view");
    touch(&mut run, at);
    assert_eq!(
        run.fixtures.bitlocker_step_asked(),
        Some(BitLockerStep::Suspend)
    );
    (run, at)
}

/// Invariant: A refusal said above the button that was pressed leaves the button under the pointer.
/// Regression: The Start page kept its scroll as its content changed, so the button moved from under the pointer and the next press met something else (main 2c934614e).
/// Owner: app
#[test]
fn the_pressed_button_stays_under_the_pointer_when_a_line_appears_above_it() {
    let (mut run, at) = suspend_touched();
    run.fixtures
        .bitlocker_step_ends(Err(Reason::NoAdmin), drive(Protection::On, None));
    run.settle();
    touch(&mut run, at);
    assert_eq!(
        run.fixtures.bitlocker_step_asked(),
        Some(BitLockerStep::Suspend)
    );
}

/// Invariant: Where the button pressed gives way to another, what stood above it keeps its place, so the next button is under the pointer.
/// Regression: Suspend's answer moved Resume from under the pointer (main 2c934614e).
/// Owner: app
#[test]
fn the_next_button_is_under_the_pointer_when_the_pressed_one_is_gone() {
    let (mut run, at) = suspend_touched();
    // The warning about the other product goes while Windows works, above the button.
    run.tell(SystemFact::OtherEncryption(None));
    run.fixtures
        .bitlocker_step_ends(Ok(()), drive(Protection::Suspended, Some(3)));
    run.settle();
    touch(&mut run, at);
    assert_eq!(
        run.fixtures.bitlocker_step_asked(),
        Some(BitLockerStep::Resume)
    );
}

/// Invariant: A page that grows shorter while scrolled to its end shows its new end.
/// Regression: The offset of the longer page was kept, so what stood at the end moved up and blank space stood below it (main 2c934614e).
/// Owner: app
#[test]
fn a_page_grown_shorter_at_its_end_shows_its_end() {
    let mut run = start_page();
    wheel(&mut run, i16::MAX);
    let at = spot(&run, start(Start::Restart)).expect("Restart in view");
    // The warning about the other product and its button go.
    run.tell(SystemFact::OtherEncryption(None));
    touch(&mut run, at);
    assert!(
        run.on_screen_where(start(Start::CancelRestart)),
        "the restart sheet"
    );
}
