//! The tooltips of the top app bar's icon buttons, brought up by what a person does over the
//! device product's frame: the pointer resting on a button, the keyboard's Escape, a press
//! (`docs/DESIGN.md` §4, Tooltip).

use faraday_port::event::{Input, Key};
use faraday_port::values::Point;
use faraday_strings::EN;

use super::{AppPress, Press, Run};

/// The power button, which a wide window's bar draws as an icon.
fn power() -> Press {
    Press::App(AppPress::PowerMenu)
}

fn count(run: &Run, line: &str) -> usize {
    run.texts().iter().filter(|t| *t == line).count()
}

/// The pointer over the middle of the power button, as a mouse arrives there.
fn over_the_button(run: &mut Run) {
    let hit = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.press == power())
        .map(|h| h.rect)
        .expect("the power button is drawn");
    run.input(Input::Hover(Some(Point {
        x: hit.x + hit.w / 2,
        y: hit.y + hit.h / 2,
    })));
}

/// Time passes with the pointer at rest, in the device loop's ticks.
fn wait(run: &mut Run, ms: u64) {
    for _ in 0..ms / 50 {
        run.fixtures.advance(50);
        run.settle();
    }
}

/// Invariant: A pointer resting on the bar's power button brings its tooltip up after the delay and not before, it goes when the pointer leaves, and Escape puts a shown one away.
/// Regression: Nothing fed the tooltips from the pointer, so no icon button of the bar ever named itself (the commit that fixed it).
/// Owner: app
#[test]
fn a_pointer_resting_on_the_bar_names_the_button_after_the_delay() {
    for size in [(1024, 600, 170), (1920, 1080, 160)] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        let before = count(&run, EN.tip_power);
        over_the_button(&mut run);
        wait(&mut run, 100);
        assert_eq!(count(&run, EN.tip_power), before, "not yet at {size:?}");
        wait(&mut run, 1000);
        assert_eq!(count(&run, EN.tip_power), before + 1, "named at {size:?}");
        run.input(Input::Hover(None));
        run.rest();
        assert_eq!(count(&run, EN.tip_power), before, "gone with the pointer");
        over_the_button(&mut run);
        wait(&mut run, 2000);
        assert_eq!(count(&run, EN.tip_power), before + 1);
        run.input(Input::Key(Key::Escape));
        run.rest();
        assert_eq!(count(&run, EN.tip_power), before, "Escape puts it away");
    }
}
