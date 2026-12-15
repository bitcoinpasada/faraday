//! A fade's later steps (a change of page, of sheets or of theme) nothing else asks for draw
//! nothing: the kept frame is shown over the frame as it was last drawn, in the rows the two
//! differ in, the same pixels as each step drawn (05 §2.5, 04 §8.3). A frame at rest takes a
//! region's rows into the room the rows before it were kept in (04 K16).

use faraday_kernel::shared::settings::Choice;
use faraday_port::Adapters as _;
use faraday_port::event::Input;
use faraday_port::values::Point;
use faraday_settings::Part;

use super::{Press, Run, settings_row};

/// Both runs do `what`, then the clock moves on a refresh (16 ms) at a time until both rest;
/// every frame between is the same in both. Gives the frames the first run drew up to the last
/// step it took without drawing, and those steps.
fn both(runs: &mut [Run; 2], what: &dyn Fn(&mut Run), step: &str) -> (u64, u64) {
    for run in runs.iter_mut() {
        what(run);
    }
    assert!(
        runs[0].last() == runs[1].last(),
        "{step}: as the press left it"
    );
    let (mut drawn, mut kept, mut mid) = (0, 0, 0);
    for tick in 0..40 {
        let seen = runs[0].runtime.seen().canvas;
        for run in runs.iter_mut() {
            run.fixtures.advance(16);
            run.settle();
        }
        assert!(
            runs[0].last() == runs[1].last(),
            "{step}: the frame {tick} refreshes on"
        );
        let now = runs[0].runtime.seen().canvas;
        drawn += now.drawn - seen.drawn;
        if now.steps_kept > seen.steps_kept {
            kept += now.steps_kept - seen.steps_kept;
            mid = drawn;
        }
    }
    assert!(!runs[0].runtime.seen().turning, "{step}: at rest");
    (mid, kept)
}

/// Two runs at a size, the second drawing every step of a fade.
fn runs_at(width: u16, height: u16, dpi: u16) -> [Run; 2] {
    let mut runs = [
        Run::start_at(width, height, dpi),
        Run::start_at(width, height, dpi),
    ];
    runs.iter_mut().for_each(Run::paint);
    runs[1].runtime.draw_each_step(true);
    runs
}

/// The fade's steps were taken without drawing: the frames drawn on the way are those the page
/// itself asked for as it settled (the first step, where the press left its control hovered
/// under the pointer, and a scrollbar shown as the page opens), fewer than the steps taken.
fn drew_nothing((drawn, kept): (u64, u64), step: &str) {
    assert!(
        kept >= 5,
        "{step}: the steps were taken without drawing: {kept}"
    );
    assert!(
        drawn < kept,
        "{step}: the steps drew nothing: {drawn} frames drawn, {kept} not"
    );
}

/// Invariant: On the device app at 1024 by 600, Settings opened from Home, its Testnet sheet opened and put away, and Back to Home each draw the frame once and take every later step of the fade with nothing drawn, and every frame on the way is pixel for pixel the one drawing each step shows.
/// Regression: Every step of a change of page drew the whole frame again before the kept frame was blended over it (47 to 60 ms a step on a 4K window where main took 33); or a step taken without drawing left a row of the old page, or the frame at the end of the fade differed from the page drawn.
/// Owner: app
#[test]
fn a_change_of_page_or_of_sheets_steps_without_drawing_and_shows_what_drawing_shows() {
    let mut runs = runs_at(1024, 600, 170);
    let opened = both(&mut runs, &|run| run.touch(&settings_row()), "Settings");
    drew_nothing(opened, "Settings");
    let ask = Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    ));
    drew_nothing(
        both(&mut runs, &|run| run.touch(&ask), "the sheet"),
        "the sheet",
    );
    assert!(!runs[0].runtime.seen().sheets.is_empty(), "the sheet is up");
    let closed = both(
        &mut runs,
        &|run| run.input(Input::Back),
        "the sheet put away",
    );
    drew_nothing(closed, "the sheet put away");
    drew_nothing(
        both(&mut runs, &|run| run.input(Input::Back), "Home"),
        "Home",
    );
}

/// Invariant: On a wide window (1920 by 1080), Settings and then Set the time, a page of its own whose pane glides, step without drawing and show what drawing each step shows.
/// Regression: A step taken without drawing left the pane's glide of the step before on screen, or the pane's two places drawn over.
/// Owner: app
#[test]
fn a_change_of_page_on_a_wide_window_steps_without_drawing_and_shows_what_drawing_shows() {
    let mut runs = runs_at(1920, 1080, 160);
    drew_nothing(
        both(&mut runs, &|run| run.touch(&settings_row()), "Settings"),
        "Settings",
    );
    let set_time = Press::Settings(faraday_settings::Press::OpenSetTime);
    drew_nothing(
        both(&mut runs, &|run| run.touch(&set_time), "Set the time"),
        "Set the time",
    );
    drew_nothing(
        both(&mut runs, &|run| run.input(Input::Back), "Back"),
        "Back",
    );
}

/// Invariant: A change to the dark theme chosen in Settings' Appearance cross-fades with every later step taken without drawing, pixel for pixel the fade drawing each step shows.
/// Regression: A theme's fade drew the whole frame at each step, or a step taken without drawing blended into the light frame.
/// Owner: app
#[test]
fn a_change_of_theme_steps_without_drawing_and_shows_what_drawing_shows() {
    let mut runs = runs_at(1366, 768, 160);
    both(&mut runs, &|run| run.touch(&settings_row()), "Settings");
    let card = Press::Settings(faraday_settings::Press::OpenCard(Part::Appearance));
    both(
        &mut runs,
        &|run| {
            if run.runtime.hits().iter().any(|h| h.press == card) {
                run.touch(&card);
            }
        },
        "Appearance",
    );
    let dark = |p: &Press| {
        matches!(
            p,
            Press::Settings(faraday_settings::Press::Choose(Choice::Appearance(a))) if a.dark
        )
    };
    let fade = both(&mut runs, &|run| run.touch_where(dark), "dark");
    drew_nothing(fade, "dark");
}

/// Invariant: A press of Back part way through Settings' fade in is drawn at once and turns back to Home, the frames after it the same as drawing each step shows.
/// Regression: Input in the middle of a fade waited for the fade, or the frame kept for the steps outlived the change it was kept for and Settings' frame showed again.
/// Owner: app
#[test]
fn back_part_way_through_a_fade_is_drawn_at_once() {
    let mut runs = runs_at(1024, 600, 170);
    let (drawn, _) = both(
        &mut runs,
        &|run| {
            run.touch(&settings_row());
            for _ in 0..3 {
                run.fixtures.advance(16);
                run.settle();
            }
            let before = run.runtime.seen().canvas.drawn;
            run.input(Input::Back);
            assert!(
                run.runtime.seen().canvas.drawn > before,
                "Back is drawn at once"
            );
        },
        "Back part way",
    );
    assert!(drawn <= 3, "the steps after Back drew nothing: {drawn}");
    assert_eq!(runs[0].page(), runs[1].page());
    assert_ne!(runs[0].page(), super::settings_page(), "Home again");
}

/// Invariant: On the small panel's Settings, whose list scrolls, frames drawn at rest (the pointer coming over a control) keep the list's rows in the room the rows before them were kept in, so none is taken anew, wiped or dropped, and the rows are still kept for the next scroll.
/// Regression: Each frame at rest took the list's rows into new room and wiped and dropped the old (11.5 ms of a 4K frame at rest, 5.5 at 1892 by 2079).
/// Owner: app
#[test]
fn a_frame_at_rest_keeps_a_lists_rows_in_the_room_it_had() {
    let mut run = super::at_settings();
    for _ in 0..40 {
        run.fixtures.advance(16);
        run.settle();
    }
    let seen = run.runtime.seen().canvas;
    let hits: Vec<Point> = run
        .runtime
        .hits()
        .iter()
        .take(4)
        .map(|h| Point {
            x: h.rect.x + h.rect.w / 2,
            y: h.rect.y + h.rect.h / 2,
        })
        .collect();
    assert!(hits.len() >= 2, "controls to hover");
    for at in hits {
        for effect in run
            .runtime
            .event(faraday_port::event::Event::Input(Input::Hover(Some(at))))
        {
            run.fixtures.carry(effect);
        }
        run.fixtures.advance(16);
        run.settle();
    }
    let now = run.runtime.seen().canvas;
    assert!(now.drawn > seen.drawn + 1, "frames drawn at rest: {now:?}");
    assert!(seen.rows_room > 0, "the list's rows were kept");
    assert_eq!(now.rows_room, seen.rows_room, "no rows taken into new room");
    assert!(
        !run.runtime.seen().kept.is_empty(),
        "the rows are kept for a scroll"
    );
}
