//! The Demo's keys inside the Starter, which routes them itself (`demo_keys`): the one search,
//! the guide's key, Set the time's fields and a field of a page.

use faraday_port::event::Key;
use faraday_present::SearchPress;
use faraday_settings::Page as SettingsPage;
use faraday_settings::Press as Settings;

use super::Run;
use crate::Press;

/// The Demo, opened from its card, keeping the text it draws.
fn demo() -> Run {
    let mut run = Run::start_at(1280, 2400, 160);
    run.record_ink();
    run.touch_where(|p| {
        *p == Press::Outside(faraday_starter::Press::Home(
            faraday_starter_home::Press::Demo,
        ))
    });
    assert!(run.demo_shown());
    run
}

fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.key(Key::Char(c));
    }
}

/// Whether a press of the search's result for a tool is drawn.
fn tool_found(p: &Press) -> bool {
    matches!(p, Press::App(faraday_online::Press::Device(d))
        if matches!(faraday_device::Msg::from(d.clone()), faraday_device::Msg::Find(SearchPress::Tool(_))))
}

/// Whether the guide is up, as its sheet, its pane or its strip: one of the three closes is drawn.
fn guide_up(run: &Run) -> bool {
    use faraday_guide_sheet::{Msg as Guide, Press as G};
    run.runtime.hits().iter().any(|h| {
        matches!(&h.press, Press::App(faraday_online::Press::Device(d))
            if matches!(faraday_device::Msg::from(d.clone()),
                faraday_device::Msg::Guide(Guide::Press(G::Close | G::Expand | G::Dismiss))))
    })
}

/// Invariant: A letter typed on a menu page of the Demo goes to the one search, which lists what it matches.
/// Regression: The Starter's own routing drops the Demo's letters, so typing on the Demo finds nothing.
/// Owner: app
#[test]
fn typing_on_the_demos_home_searches() {
    let mut run = demo();
    assert!(!run.on_screen_where(tool_found));
    typed(&mut run, "invoice");
    assert!(run.on_screen_where(tool_found));
}

/// Invariant: The help key in the Demo opens the guide.
/// Regression: The help key reaches the page and not the guide, so the Demo has no guide from the keyboard.
/// Owner: app
#[test]
fn the_help_key_in_the_demo_opens_the_guide() {
    let mut run = demo();
    assert!(!guide_up(&run));
    run.key(Key::Help);
    assert!(guide_up(&run));
}

/// Invariant: On a page of the Demo with a field, what is typed is in the field.
/// Regression: The Starter sends a page's keys to the focus ring, so no field of the Demo takes typing.
/// Owner: app
#[test]
fn a_field_of_a_demo_page_takes_typing() {
    let mut run = demo();
    typed(&mut run, "invoice");
    run.touch_where(tool_found);
    assert!(!run.texts().iter().any(|t| t.contains("lnbcqq")));
    typed(&mut run, "lnbcqq");
    assert!(
        run.texts().iter().any(|t| t.contains("lnbcqq")),
        "{:?}",
        run.texts()
    );
}

/// Invariant: On Set the time in the Demo, what is typed goes to its fields and Escape returns to Settings.
/// Regression: The keys go to the search or Escape leaves Settings, so the time cannot be typed in the Demo.
/// Owner: app
#[test]
fn set_the_time_in_the_demo_takes_digits_and_escape_returns_to_settings() {
    let mut run = demo();
    let settings = Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
        SettingsPage::Settings,
    )));
    let open = Press::Settings(Settings::OpenSetTime);
    run.touch_where(|p| *p == settings);
    run.touch_where(|p| *p == open);
    assert!(!run.on_screen_where(|p| *p == open));
    let before = run.texts();
    typed(&mut run, "7");
    assert!(run.texts() != before, "{before:?}");
    // The first Escape leaves the field, the next one the page.
    run.key(Key::Escape);
    run.key(Key::Escape);
    assert!(run.on_screen_where(|p| *p == open), "back on Settings");
}
