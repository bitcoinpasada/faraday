//! A wall second draws a frame only where the screen shows the time or something that runs: a
//! screen at rest draws nothing however long it rests (05 §2.5).

use faraday_port::Adapters as _;

use super::{Press, Run, settings_row};

/// The ticks of one wait: a twentieth of a second, so twenty make a wall second.
const TICK_MS: u64 = 50;

/// `ticks` ticks of the clock, each handled as the device's loop handles it; the frames they drew.
fn frames_over(run: &mut Run, ticks: usize) -> usize {
    let mut frames = 0;
    for _ in 0..ticks {
        run.fixtures.advance(TICK_MS);
        loop {
            let mut moved = false;
            while let Some(event) = run.fixtures.poll() {
                moved = true;
                for effect in run.runtime.event(event) {
                    run.fixtures.carry(effect);
                }
                frames += usize::from(run.runtime.frame().is_some());
            }
            for effect in run.runtime.woken() {
                moved = true;
                run.fixtures.carry(effect);
            }
            frames += usize::from(run.runtime.frame().is_some());
            if !moved {
                break;
            }
        }
    }
    frames
}

/// The system's randomness answers, as on the device: the session holds its seed and asks for
/// no more at rest (without it the session asks each second, and its answer is a message).
fn with_randomness(run: &mut Run) {
    run.fixtures.randomness([7; 32]);
    run.rest();
    // What still moves from the last press (a change of page) ends.
    frames_over(run, 20);
}

/// Six seconds of ticks: 120 of them, six wall seconds turning.
const TICKS: usize = 120;
const SECONDS: usize = 6;

/// Invariant: Home at rest draws no frame over 120 ticks while six wall seconds turn.
/// Regression: Each wall second's notice of the time went to every part and counted as a dispatch, so a whole frame was drawn every second at rest, forever.
/// Owner: app
#[test]
fn home_at_rest_draws_nothing_as_the_seconds_turn() {
    let mut run = Run::start();
    with_randomness(&mut run);
    assert_eq!(frames_over(&mut run, TICKS), 0, "Home drew at rest");
    let mut run = Run::start_at(1024, 600, 170);
    with_randomness(&mut run);
    assert_eq!(frames_over(&mut run, TICKS), 0, "Home drew at rest");
}

/// Invariant: Settings, which shows the live clock, draws one frame at each new wall second and none between, and the time it shows moves on.
/// Regression: Only a frame for something else would have moved the clock on, so a screen that shows the time would stand still once nothing drew at rest.
/// Owner: app
#[test]
fn settings_draws_its_clock_once_a_second() {
    let mut run = Run::start_at(1024, 600, 170);
    run.touch(&settings_row());
    // The live clock stands by Set the time.
    run.scroll_to(&Press::Settings(faraday_settings::Press::OpenSetTime));
    run.watch_text();
    with_randomness(&mut run);
    let before = run.texts();
    assert_eq!(frames_over(&mut run, TICKS), SECONDS, "one frame a second");
    assert_ne!(before, run.texts(), "the time shown moved on");
}

/// Invariant: The codes screen draws one frame at each new wall second, the seconds left moving on, and none between.
/// Regression: The codes' time left changes the model at each second with no effect, so it would stand still once a second's notice drew nothing by itself.
/// Owner: app
#[test]
fn the_codes_draw_their_time_left_once_a_second() {
    let mut run = super::codes::at_the_codes(480, 640, 286);
    run.watch_text();
    with_randomness(&mut run);
    let before = run.texts();
    assert_eq!(frames_over(&mut run, TICKS), SECONDS, "one frame a second");
    assert_ne!(before, run.texts(), "the seconds left moved on");
}
