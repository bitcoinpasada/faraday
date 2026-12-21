//! A Start page that changes in place (`docs/STARTER.md` §3.1d): what was pressed stays where it
//! was on screen, and a page grown shorter shows its end.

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

/// The top and foot of the control that sends a press `is`.
fn at(run: &Run, is: impl Fn(&Press) -> bool) -> Option<(i32, i32)> {
    let hit = run.runtime.hits().iter().find(|h| is(&h.press))?;
    Some((hit.rect.y, hit.rect.bottom()))
}

/// Invariant: A refusal said above the button that was pressed leaves the button under the pointer.
/// Regression: The Start page kept its scroll as its content changed, so the button moved from under the pointer and the next press met something else (main 2c934614e).
/// Owner: app
#[test]
fn the_pressed_button_stays_where_it_was_when_a_line_appears_above_it() {
    let mut run = start_page();
    for _ in 0..40 {
        match at(&run, start(Start::Suspend)) {
            Some((top, foot)) if top > 100 && foot < 300 => break,
            _ => wheel(&mut run, 40),
        }
    }
    let was = at(&run, start(Start::Suspend)).expect("Suspend in view");
    run.touch_where(start(Start::Suspend));
    run.fixtures
        .bitlocker_step_ends(Err(Reason::NoAdmin), drive(Protection::On, None));
    run.settle();
    let now = at(&run, start(Start::Suspend)).expect("Suspend in view");
    assert!((now.0 - was.0).abs() <= 1, "from {was:?} to {now:?}");
    run.touch_where(start(Start::Suspend));
    assert_eq!(
        run.fixtures.bitlocker_step_asked(),
        Some(BitLockerStep::Suspend)
    );
}

/// Invariant: A page that grows shorter while scrolled to its end shows its new end, and turning on moves nothing.
/// Regression: The offset of the longer page was kept, so blank space stood below the last control (main 2c934614e).
/// Owner: app
#[test]
fn a_page_grown_shorter_at_its_end_shows_its_end() {
    let mut run = start_page();
    wheel(&mut run, i16::MAX);
    // The page's last control; the bar below the page does not scroll.
    let lowest = |run: &Run| at(run, start(Start::Restart)).expect("Restart in view").1;
    let end = lowest(&run);
    // The warning about the other product and its button go.
    run.tell(SystemFact::OtherEncryption(None));
    assert_eq!(
        lowest(&run),
        end,
        "the page's end stays at the window's foot"
    );
    wheel(&mut run, 200);
    assert_eq!(lowest(&run), end);
}
