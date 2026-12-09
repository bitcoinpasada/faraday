//! The canvas the frames are drawn on is kept from one frame to the next, run whole: a screen
//! drawn again fills no glyph again, a turn of the screen or a change of Display scale draws on a
//! canvas made for it, and a lock leaves no record of the glyphs drawn (05 §2.5, §7.2 step 7).

use faraday_kernel::settings::Choice;
use faraday_port::values::Orientation;

use super::rotation_turns::{in_view, portrait, rotation};
use super::{AppPress, Input, Press, Run, settings_row};

/// Invariant: Home drawn again after Settings starts with the glyphs the frames before filled, and fills none of its own again, on one canvas.
/// Regression: Each frame was drawn on a canvas made for it, with empty caches: every glyph on the screen was filled from its outline again at every frame, and the pixels allocated afresh.
/// Owner: runtime
#[test]
fn home_drawn_again_fills_no_glyph_again() {
    let mut run = Run::start_at(1024, 600, 170);
    let home = run.page();
    let first = run.runtime.seen().canvas;
    assert_eq!(first.made, 1, "one canvas at start");
    assert!(first.glyphs > 0, "Home drew its text");
    run.touch(&settings_row());
    run.rest();
    assert_ne!(run.page(), home, "Settings is open");
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), home, "Back is Home again");
    let again = run.runtime.seen().canvas;
    assert_eq!(again.made, 1, "still the one canvas");
    assert!(
        again.glyphs_found >= first.glyphs,
        "the frame began with Home's glyphs cached: {again:?}, {first:?}"
    );
    assert_eq!(
        again.glyphs, again.glyphs_found,
        "Home drawn again filled no glyph from its outline"
    );
}

/// Invariant: Turning the screen to portrait and choosing a Display scale each draw the next frame on a canvas made for the new size or scale, laid out for it, and frames after them keep that canvas.
/// Regression: A canvas kept from frame to frame and not made anew would draw a turned screen at the old size, or text at the old scale.
/// Owner: runtime
#[test]
fn a_turn_or_a_scale_draws_on_a_canvas_made_for_it() {
    let mut run = Run::start_at(1024, 600, 170);
    run.touch(&settings_row());
    assert_eq!(run.runtime.seen().canvas.made, 1);
    in_view(&mut run, &rotation(Orientation::Portrait));
    run.touch(&rotation(Orientation::Portrait));
    assert!(portrait(&mut run), "the screen turned");
    assert_eq!(run.runtime.seen().canvas.made, 2, "made anew for the turn");
    let tallest = |run: &Run| run.runtime.hits().iter().map(|h| h.rect.h).max();
    let before = tallest(&run);
    let bigger = Press::Settings(faraday_settings::Press::Choose(Choice::Scale(150)));
    in_view(&mut run, &bigger);
    run.touch(&bigger);
    run.rest();
    assert_eq!(run.runtime.seen().canvas.made, 3, "made anew for the scale");
    assert!(tallest(&run) > before, "the controls are drawn larger");
    run.input(Input::Back);
    run.rest();
    let kept = run.runtime.seen().canvas;
    assert_eq!(kept.made, 3, "the frames after keep it");
    assert!(kept.glyphs_found > 0);
}

/// Invariant: After a lock the runtime keeps no canvas and no glyph of the frames before it.
/// Regression: The kept canvas would outlive the lock with the last frame's pixels and the record of which glyphs were drawn.
/// Owner: runtime
#[test]
fn a_lock_leaves_no_glyph_record() {
    let mut run = Run::start();
    assert!(run.runtime.seen().canvas.glyphs > 0, "Home drew its text");
    // Testnet is the next start's: the Lock sheet asks, and its Lock carries the mode.
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    let ask = Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    ));
    run.touch(&ask);
    run.rest();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    run.rest();
    assert!(run.fixtures.kept().is_some(), "the lock went through");
    assert_eq!(run.runtime.seen().canvas.glyphs, 0, "no glyph record");
}
