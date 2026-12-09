//! In Faraday Demo a frame hands the window the rows it changed and no others, and a window that
//! copies only those rows shows every frame whole (spec 02 §5, `docs/FRAMES.md` §1 step 4).

use faraday_port::event::{Input, Key};
use faraday_port::values::Point;

use super::Run;
use crate::Press;

/// The rows where `a` and `b`, frames `width` pixels wide, differ, as `(first, end)` runs.
fn rows_between(a: &[u8], b: &[u8], width: u16) -> Vec<(usize, usize)> {
    let stride = usize::from(width) * 4;
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (y, (p, q)) in a
        .chunks_exact(stride)
        .zip(b.chunks_exact(stride))
        .enumerate()
    {
        if p != q {
            match runs.last_mut() {
                Some(last) if last.1 == y => last.1 = y + 1,
                _ => runs.push((y, y + 1)),
            }
        }
    }
    runs
}

/// The window, given only the rows each frame said, shows the frame drawn.
fn shows_whole(run: &Run, step: &str) {
    assert!(
        run.fixtures.panel() == run.last.as_slice(),
        "{step}: the window shows the frame drawn"
    );
}

/// The clock moves on a tenth of a second at a time, the window checked at each frame.
fn ticks(run: &mut Run, step: &str) {
    for tick in 0..8 {
        run.fixtures.advance(100);
        run.settle();
        shows_whole(run, &format!("{step}, {tick} tenths on"));
    }
}

fn settings() -> Press {
    Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
        faraday_settings::Page::Settings,
    )))
}

/// Invariant: In Faraday Demo at 1366 by 768, Tab moving the focus ring from one control to the next hands the window the rows the ring left and reached and no others, a small part of the frame, and the window given only those rows shows the frame drawn.
/// Regression: Every frame said the whole display changed, so the window copied, converted and damaged every row of the frame for a ring that moved (`docs/FRAMES.md` §1).
/// Owner: app
#[test]
fn the_focus_moving_hands_the_window_its_rows_alone() {
    let mut run = Run::start_at(1366, 768, 160);
    run.input(Input::Key(Key::Tab));
    shows_whole(&run, "the ring on the first control");
    let before = run.last.clone();
    run.input(Input::Key(Key::Tab));
    let differ = rows_between(&before, &run.last, 1366);
    assert!(!differ.is_empty(), "the ring moved");
    assert_eq!(run.fixtures.said(), differ.as_slice(), "the rows said");
    let said: usize = differ.iter().map(|(a, b)| b - a).sum();
    assert!(said < 768 / 4, "a few rows, not the frame: {said}");
    shows_whole(&run, "the ring on the next control");
}

/// Invariant: In Faraday Demo, a window that copies only the rows each frame says it changed shows every frame whole through a press that changes the page, the change of theme's crossfade, Back, a resize, a change of scale and a lock; the first frame after a resize and after a lock says the whole display.
/// Regression: A frame drawn but not taken by the window lost its rows from the next one's list, or a frame after a lock was compared with the zeroed buffer, so the window kept a stripe of an older picture.
/// Owner: app
#[test]
fn the_window_given_only_the_rows_said_shows_every_frame_whole() {
    let mut run = Run::start_at(1366, 768, 160);
    shows_whole(&run, "the start");
    run.touch(&settings());
    shows_whole(&run, "Settings pressed");
    ticks(&mut run, "Settings");
    // Dark, chosen on Settings' Appearance card: the change of theme crossfades.
    let dark = |p: &Press| {
        matches!(
            p,
            Press::Settings(faraday_settings::Press::Choose(
                faraday_kernel::settings::Choice::Appearance(a)
            )) if a.dark
        )
    };
    for _ in 0..60 {
        if run.on_screen_where(dark) {
            break;
        }
        run.input(Input::Wheel {
            at: Point { x: 683, y: 384 },
            dx: 0,
            dy: 40,
        });
        shows_whole(&run, "Settings scrolled");
    }
    let press = run
        .runtime
        .hits()
        .iter()
        .find(|h| dark(&h.press))
        .map(|h| h.press.clone())
        .expect("Dark is drawn");
    run.touch(&press);
    shows_whole(&run, "Dark pressed");
    ticks(&mut run, "the change of theme");
    run.input(Input::Back);
    shows_whole(&run, "Back");
    ticks(&mut run, "Home again");
    // A resize, then a change of scale, as the window tells them.
    run.fixtures.resize(1100, 700, 160);
    run.settle();
    assert_eq!(
        run.fixtures.said(),
        &[(0, 700)],
        "a resize: the whole display"
    );
    shows_whole(&run, "a resize");
    ticks(&mut run, "a resize");
    // A change of scale keeps the size: the frame is compared with the one before.
    run.fixtures.resize(1100, 700, 240);
    run.settle();
    shows_whole(&run, "a change of scale");
    ticks(&mut run, "a change of scale");
    // The Lock a change to Testnet asks for: the app is built again in the one process.
    run.touch(&settings());
    ticks(&mut run, "Settings again");
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    ticks(&mut run, "the Lock sheet");
    run.touch(&Press::App(faraday_online::Press::Device(
        faraday_device::Press::Power(faraday_power::Press::Lock),
    )));
    assert_eq!(
        run.fixtures.said(),
        &[(0, 700)],
        "the lock: the whole display"
    );
    shows_whole(&run, "the lock");
    ticks(&mut run, "after the lock");
}
