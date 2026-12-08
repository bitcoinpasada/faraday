//! The marks on a stick pill the app asks for: pulses that hold, a flash while a step waits, and
//! the frames they ask for (DESKTOP-HOST §3, §8).

use super::{AidsModel, Mark, StripModel, draw};
use faraday_atoms::motion::MotionStore;
use faraday_atoms::ui::testing::{P, at_rest, canvas_sized};
use faraday_atoms::{Offered, Shown, Style, Theme, Ui, button::ButtonModel};

fn one(label: &'static str) -> ButtonModel<'static, P> {
    ButtonModel {
        label: Shown::plain(label),
        style: Style::Tonal,
        offered: Offered::Yes(P(1)),
        chosen: false,
        icon: None,
    }
}

fn strip(marks: Vec<Mark>) -> StripModel<'static, P> {
    StripModel {
        head: Shown::plain(""),
        sticks: vec![one("Boot stick · in")],
        marks,
        fold: None,
        controls: Vec::new(),
        size: one("Size"),
        size_short: one("Size"),
        menu: Vec::new(),
        menu_at_fold: false,
        scroll: 0,
        pan: Box::new(|_| P(2)),
        scroll_key: 0,
        menu_open: false,
        menu_away: None,
        focus: true,
        drop: false,
        aids: AidsModel::none(),
    }
}

/// What a strip frame shows of the pill at `now_ms` (the sum of the pixels along a row inside the
/// pill, above its label) and whether it asks another frame.
fn frame(
    m: &StripModel<'static, P>,
    motion: &mut MotionStore,
    now_ms: u64,
    reduce: bool,
) -> (u32, bool) {
    let mut c = canvas_sized(160, (640, 480));
    let pointer = at_rest(None);
    let mut ui = Ui::new(&mut c, Theme::default(), 1.0, motion, &pointer, false);
    ui.set_now_ms(now_ms);
    ui.set_reduce_motion(reduce);
    draw(m, &mut ui);
    let moving = format!("{:?}", ui.finish().pace) == "Moving";
    let sum = (0..640)
        .map(|x| {
            let (r, g, b) = faraday_atoms::ui::testing::pixel(&c, x, 432);
            u32::from(r) + u32::from(g) + u32::from(b)
        })
        .sum();
    (sum, moving)
}

/// Invariant: A stick pill the app asks for is marked, its layer rises and falls three times and then holds the steady highlight, and a frame is asked only while it pulses.
/// Regression: The asked pill is plain, pulses for ever, never pulses, or holds no highlight after its pulses.
/// Owner: kit
#[test]
fn an_asked_pill_pulses_three_times_then_holds() {
    let plain = strip(vec![Mark::No]);
    let asked = strip(vec![Mark::Asked]);
    let mut m = MotionStore::new();
    let (bare, _) = frame(&plain, &mut m, 1_000, false);
    let mut m = MotionStore::new();
    let (start, moving) = frame(&asked, &mut m, 1_000, false);
    assert_ne!(start, bare, "the asked pill is marked");
    assert!(moving, "a pulse asks a frame");
    // Step along until the pill asks no more frames, counting the tops of its pulses.
    let mut peaks = 0;
    let mut last = start;
    let mut rising = true;
    let mut t = 1_000;
    let mut held = start;
    let mut still = moving;
    while still {
        t += 50;
        assert!(t < 30_000, "the pulses end");
        let (now, now_moving) = frame(&asked, &mut m, t, false);
        if rising && now < last {
            peaks += 1;
            rising = false;
        } else if !rising && now > last {
            rising = true;
        }
        last = now;
        held = now;
        still = now_moving;
    }
    assert_eq!(peaks, 3, "three pulses");
    let (later, later_moving) = frame(&asked, &mut m, 60_000, false);
    assert!(!later_moving, "a held pill asks no frame");
    assert_eq!(held, later);
    assert_ne!(held, bare, "the steady highlight stays");
    // Not asked any more: plain again, and asked anew it pulses again.
    let (gone, _) = frame(&plain, &mut m, 61_000, false);
    assert_eq!(gone, bare);
    let (again, again_moving) = frame(&asked, &mut m, 62_000, false);
    assert!(again_moving);
    assert_eq!(again, start);
}

/// Invariant: A pill whose stick a step waits to be pulled flashes for as long as the step waits, starting marked, fading out and back once each flash, and asks a frame throughout.
/// Regression: The pill stops flashing while the step still waits, starts unmarked, or flashes without asking frames so it freezes.
/// Owner: kit
#[test]
fn a_pull_wait_pill_flashes_while_the_step_waits() {
    let plain = strip(vec![Mark::No]);
    let flash = strip(vec![Mark::Flash]);
    let mut m = MotionStore::new();
    let (bare, _) = frame(&plain, &mut m, 1_000, false);
    let mut m = MotionStore::new();
    let (start, moving) = frame(&flash, &mut m, 1_000, false);
    assert_ne!(start, bare, "it starts marked");
    assert!(moving);
    // Over a few seconds the mark goes out and comes back in, and every frame asks the next.
    let mut out_at = None;
    let mut back = 0;
    for t in (1_010..9_000).step_by(10) {
        let (now, now_moving) = frame(&flash, &mut m, t, false);
        assert!(now_moving, "it asks a frame at {t}");
        if now == bare {
            out_at.get_or_insert(t);
        } else if now == start && out_at.is_some_and(|o| o < t) {
            back += 1;
        }
    }
    assert!(out_at.is_some(), "the mark goes out");
    assert!(back > 0, "and comes back in");
    let (_, late_moving) = frame(&flash, &mut m, 60_000, false);
    assert!(late_moving, "it flashes for as long as the step waits");
    let (out, out_moving) = frame(&plain, &mut m, 90_000, false);
    assert_eq!(out, bare);
    assert!(!out_moving, "it stops when the stick is out");
}

/// Invariant: Under Reduce motion an asked pill and a flashing pill hold the steady highlight and no frame is asked; with nothing asked no frame is asked either.
/// Regression: Reduce motion still pulses or flashes the pill, or a steady strip keeps asking for frames.
/// Owner: kit
#[test]
fn reduce_motion_holds_the_marks_steady_and_asks_no_frame() {
    let mut steady = None;
    for mark in [Mark::Asked, Mark::Flash] {
        let m = strip(vec![mark]);
        let mut store = MotionStore::new();
        let mut seen = Vec::new();
        for t in [1_000, 1_200, 1_800, 2_400] {
            let (sum, moving) = frame(&m, &mut store, t, true);
            assert!(!moving, "{mark:?} asks no frame at {t}");
            seen.push(sum);
        }
        assert!(seen.iter().all(|s| *s == seen[0]), "{mark:?} holds steady");
        let plain = frame(&strip(vec![Mark::No]), &mut MotionStore::new(), 1_000, true).0;
        assert_ne!(seen[0], plain, "{mark:?} stays marked");
        // Both marks hold the same steady highlight.
        assert_eq!(*steady.get_or_insert(seen[0]), seen[0]);
    }
    let (_, moving) = frame(&strip(Vec::new()), &mut MotionStore::new(), 1_000, false);
    assert!(!moving, "nothing asked, no frame");
}
