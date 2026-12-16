//! Settings' Run again, as a person presses it: the line says how the self-test ended.

use faraday_strings::EN;

use super::{AppPress, Page, Press, Run};

/// Invariant: Run again on Settings says at once how the self-test ended, in a line over the page, where the line beside the button may already have read the same.
/// Regression: Run again gave no sign it had run when the result was the same as before (main 798d0c73c).
/// Owner: app
#[test]
fn run_again_says_how_the_self_test_ended() {
    let mut run = Run::start_at(1280, 800, 96);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(Page::Settings(
        faraday_settings::Page::Settings,
    ))));
    run.rest();
    let again = Press::Settings(faraday_settings::Press::SelfTest);
    for _ in 0..40 {
        if run.draws_where(|p| *p == again) {
            break;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 700, y: 400 },
            dx: 0,
            dy: 120,
        });
        run.rest();
    }
    run.touch(&again);
    run.rest();
    let said = EN.settings_selftest_toast_passed.replace("{}", "all");
    assert!(
        run.texts().iter().any(|t| *t == said),
        "{:?}",
        run.texts()
    );
}
