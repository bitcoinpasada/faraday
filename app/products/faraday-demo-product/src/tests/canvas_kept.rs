//! In Faraday Demo a lock rebuilds the app in the same process: the frames after it are drawn on
//! a canvas made after the lock, with no glyph of the frames before (05 §7.2 step 7).

use super::Run;
use crate::Press;

/// Invariant: In Faraday Demo, after the Lock a change to Testnet asks for, the first frame drawn is drawn on a new canvas that began with no glyph cached, and the frames after it keep that canvas.
/// Regression: The canvas kept from frame to frame outlived the lock in the one process, carrying the record of the glyphs the scope drew into the next build.
/// Owner: runtime
#[test]
fn the_frames_after_a_lock_start_on_a_new_canvas() {
    let mut run = Run::start();
    let before = run.runtime.seen().canvas;
    assert!(before.glyphs > 0, "the first page drew its text");
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Settings(faraday_settings::Page::Settings),
    )));
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    settle(&mut run);
    // The Lock sheet asks at once, and its Lock carries the mode over the restart.
    run.touch(&Press::App(faraday_online::Press::Device(
        faraday_device::Press::Power(faraday_power::Press::Lock),
    )));
    settle(&mut run);
    assert!(
        !run.on_screen(&Press::Settings(faraday_settings::Press::ModeAsk(
            faraday_settings::ModeAsked::Testnet
        ))),
        "the lock took Settings away"
    );
    let after = run.runtime.seen().canvas;
    assert!(after.made > before.made, "a canvas made after the lock");
    assert!(after.glyphs > 0, "the page after the lock drew its text");
}

/// The motion after a press run to its end.
fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}
