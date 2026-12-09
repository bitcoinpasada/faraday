//! In Faraday Demo a control shows the pointer over it: the pointer coming over another control
//! draws one frame at the next tick with that control hovered, and moving within one draws
//! nothing (spec 04 §7.1, `docs/MOTION.md` §3.2).

use faraday_port::Adapters as _;
use faraday_port::event::{Event, Input};
use faraday_port::values::Point;

use super::Run;
use crate::Press;

fn settings() -> Press {
    Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
        faraday_settings::Page::Settings,
    )))
}

/// The pointer moves to `at`; whether the runtime drew a frame for the move itself.
fn hover(run: &mut Run, at: Point) -> bool {
    for effect in run.runtime.event(Event::Input(Input::Hover(Some(at)))) {
        run.fixtures.carry(effect);
    }
    run.runtime.frame().is_some()
}

/// The screen's next refresh: the tick, and the frame it draws, if any, presented.
fn tick(run: &mut Run) -> bool {
    run.fixtures.advance(16);
    while let Some(event) = run.fixtures.poll() {
        for effect in run.runtime.event(event) {
            run.fixtures.carry(effect);
        }
    }
    match run.runtime.frame() {
        Some(f) => {
            run.fixtures.present(&f);
            run.last = f.rgba.to_vec();
            true
        }
        None => false,
    }
}

/// A control as drawn: its left, top, width and height in pixels.
#[derive(Clone, Copy)]
struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// The pixels of `rect` in a frame `width` pixels wide.
fn inside(frame: &[u8], width: i32, rect: Area) -> Vec<u8> {
    let stride = usize::try_from(width).unwrap() * 4;
    let (x0, x1) = (
        usize::try_from(rect.x).unwrap() * 4,
        usize::try_from(rect.x + rect.w).unwrap() * 4,
    );
    (rect.y..rect.y + rect.h)
        .flat_map(|y| {
            let at = usize::try_from(y).unwrap() * stride;
            frame[at + x0..at + x1].to_vec()
        })
        .collect()
}

fn middle(rect: Area) -> Point {
    Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    }
}

/// Invariant: In Faraday Demo at 1366 by 768, the pointer coming over a control draws no frame for the move itself; the next tick draws one, with that control hovered, and the window shows it; moving within the control draws nothing, at the move or at the ticks after; coming over the next control draws one frame at the next tick, that control hovered and the first as it was before the pointer came.
/// Regression: A pointer moving over a control drew no frame at all (only a scrollbar's edge asked one), so a control showed it was under the pointer only when something else drew; or each pointer event drew a frame of its own, several between two refreshes.
/// Owner: app
#[test]
fn the_pointer_coming_over_a_control_draws_it_hovered_at_the_next_tick() {
    let mut run = Run::start_at(1366, 768, 160);
    let hits = run.runtime.hits();
    let top = hits.iter().map(|h| h.layer).max();
    let first = hits
        .iter()
        .find(|h| Some(h.layer) == top && h.press == settings())
        .map(|h| Area {
            x: h.rect.x,
            y: h.rect.y,
            w: h.rect.w,
            h: h.rect.h,
        })
        .expect("Settings is on the screen");
    // The nearest other control, apart from Settings.
    let next = hits
        .iter()
        .filter(|h| Some(h.layer) == top && h.press != settings())
        .map(|h| Area {
            x: h.rect.x,
            y: h.rect.y,
            w: h.rect.w,
            h: h.rect.h,
        })
        .filter(|r| r.y >= first.y + first.h || r.y + r.h <= first.y)
        .min_by_key(|r| (r.y - first.y).abs() + (r.x - first.x).abs())
        .expect("another control");
    // The start's motion runs out: a tick draws nothing.
    let mut ticks = 0;
    while tick(&mut run) {
        ticks += 1;
        assert!(ticks < 200, "the start comes to rest");
    }
    let at_rest = run.last.clone();

    assert!(
        !hover(&mut run, middle(first)),
        "no frame for the move itself"
    );
    assert!(tick(&mut run), "the tick draws the control hovered");
    assert_ne!(
        inside(&run.last, 1366, first),
        inside(&at_rest, 1366, first),
        "Settings is drawn hovered"
    );
    assert!(
        run.fixtures.panel() == run.last.as_slice(),
        "the window shows it"
    );

    let within = Point {
        x: first.x + 2,
        y: first.y + 2,
    };
    assert!(!hover(&mut run, within), "a move within it draws nothing");
    for _ in 0..3 {
        assert!(!tick(&mut run), "nor do the ticks after");
    }

    assert!(
        !hover(&mut run, middle(next)),
        "no frame for the move itself"
    );
    assert!(tick(&mut run), "the tick draws the next control hovered");
    assert_ne!(
        inside(&run.last, 1366, next),
        inside(&at_rest, 1366, next),
        "the next control is drawn hovered"
    );
    assert_eq!(
        inside(&run.last, 1366, first),
        inside(&at_rest, 1366, first),
        "Settings is as it was before the pointer came"
    );
    assert!(
        run.fixtures.panel() == run.last.as_slice(),
        "the window shows it"
    );
}
