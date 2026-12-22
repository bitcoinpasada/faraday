use faraday_port::event::Key;
use faraday_starter_home::Press as HomePress;

use super::Run;
use crate::Press;

fn demo_card(p: &Press) -> bool {
    *p == Press::Outside(faraday_starter::Press::Home(HomePress::Demo))
}

/// Invariant: Pressing the Demo card on the Starter's Home shows Faraday Demo, and when Back at the Demo's Home ends it the Starter's Home shows again with its Demo card to press.
/// Regression: The Starter keeps showing a Demo whose scope has closed, so the window draws an empty page and the card cannot be pressed again.
/// Owner: app
#[test]
fn the_demo_card_opens_the_demo_and_home_shows_when_it_closes() {
    let mut run = Run::start();
    assert!(run.on_screen_where(demo_card));
    assert!(!run.demo_shown());
    run.touch_where(demo_card);
    assert!(run.demo_shown());
    assert!(!run.on_screen_where(demo_card));
    // Back at the Demo's Home has nothing to ask about here, so the Demo ends.
    run.key(Key::Escape);
    assert!(!run.demo_shown());
    assert!(run.on_screen_where(demo_card));
    // The card opens the Demo again.
    run.touch_where(demo_card);
    assert!(run.demo_shown());
}

/// Invariant: When the Demo's sticks could not be prepared the Starter stays on Home and shows no page of the Demo.
/// Regression: A failed preparation opens the Demo anyway, so the Demo runs over sticks that are not there.
/// Owner: app
#[test]
fn sticks_that_could_not_be_prepared_leave_the_starter_on_home() {
    let mut run = Run::start_sticks_refused();
    run.touch_where(demo_card);
    assert!(!run.demo_shown());
    assert!(run.on_screen_where(demo_card));
}

/// Invariant: The window's close while the Demo is shown ends the Demo and shows the Starter's Home; from Home it ends the Starter.
/// Regression: The window's close ends the Starter while the Demo is shown, so a person who closes the Demo loses the Starter with it.
/// Owner: app
#[test]
fn the_window_close_over_the_demo_returns_to_home() {
    let mut run = Run::start();
    run.touch_where(demo_card);
    assert!(run.demo_shown());
    run.close();
    assert!(!run.fixtures.ended());
    assert!(!run.demo_shown());
    assert!(run.on_screen_where(demo_card));
    run.close();
    assert!(run.fixtures.ended());
}

/// Invariant: Back in the Demo goes back a page inside it, and ends the Demo only from the Demo's Home.
/// Regression: The Starter takes the Demo's Back key as its own, so a person three pages into the Demo is put out on Home, or asked to close it.
/// Owner: app
#[test]
fn back_on_a_page_of_the_demo_stays_in_the_demo() {
    let settings = Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
        faraday_settings::Page::Settings,
    )));
    let mut run = Run::start();
    run.touch_where(demo_card);
    run.touch_where(|p| *p == settings);
    assert!(run.on_screen_where(|p| matches!(p, Press::Settings(_))));
    run.key(Key::Escape);
    assert!(run.demo_shown());
    assert!(!run.on_screen_where(|p| matches!(p, Press::Settings(_))));
    run.key(Key::Escape);
    assert!(!run.demo_shown());
    assert!(run.on_screen_where(demo_card));
}
