use faraday_port::event::Key;

use super::Run;
use crate::Press;

fn appearance_row(p: &Press) -> bool {
    *p == Press::Outside(faraday_starter::Press::Home(
        faraday_starter_home::Press::Appearance,
    ))
}

fn way_back(p: &Press) -> bool {
    *p == Press::Outside(faraday_starter::Press::Back)
}

/// Invariant: On a page of the Starter's opened from Home the top app bar has a back arrow and so does the Back key, and each shows Home again.
/// Regression: The Starter's bar has no way back, or its arrow reaches the composite, which drops it, so a person on Appearance cannot return to Home but by the keyboard.
/// Owner: app
#[test]
fn the_back_arrow_and_the_back_key_over_appearance_show_home() {
    let mut run = Run::start();
    assert!(!run.on_screen_where(way_back));
    run.touch_where(appearance_row);
    assert!(run.on_screen_where(way_back));
    assert!(!run.on_screen_where(appearance_row));
    run.touch_where(way_back);
    assert!(!run.on_screen_where(way_back));
    assert!(run.on_screen_where(appearance_row));
    run.touch_where(appearance_row);
    run.key(Key::Escape);
    assert!(run.on_screen_where(appearance_row));
}

/// Invariant: The Starter's window close ends the Starter.
/// Regression: The close is sent into the Demo's scope, which only closes the Demo, so the Starter's window cannot be closed.
/// Owner: app
#[test]
fn the_window_close_ends_the_starter() {
    let mut run = Run::start();
    assert!(!run.fixtures.ended());
    run.close();
    assert!(run.fixtures.ended());
}
