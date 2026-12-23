//! The strip's shedding at a narrow window: the order Faraday Demo's host gave controls up.

use super::fit::{Fit, Sticks, Widths, fit};
use super::{AidButton, AidsModel, DieModel, StripModel, draw};
use faraday_atoms::motion::MotionStore;
use faraday_atoms::ui::testing::{P, at_rest, canvas_sized};
use faraday_atoms::{Offered, Shown, Style, Theme, Ui, button::ButtonModel};

/// Three sticks of 100, a fold pill of 90 (80 reading "Sticks"), Samples 80, Size 120 (60 alone),
/// the name 50.
fn widths<'a>(sticks: &'a [f32], fold: &'a dyn Fn(usize, bool) -> f32) -> Widths<'a> {
    Widths {
        head: 50.0,
        sticks,
        fold,
        fixed: 80.0,
        die: 0.0,
        size: 120.0,
        size_short: 60.0,
        aids: &[],
        main: None,
        more: None,
    }
}

fn fold(_: usize, short: bool) -> f32 {
    if short { 80.0 } else { 90.0 }
}

/// Invariant: A narrowing strip gives up, in turn, the later sticks (folded into "Sticks · N" after the boot stick), Size's name, the sticks as one pill, and the mode's name; a wide one keeps all.
/// Regression: A narrow window drops Samples or Size, or folds the boot stick, or keeps every stick pill and runs off the window.
/// Owner: kit
#[test]
fn a_narrow_strip_sheds_in_the_hosts_order() {
    let sticks = [100.0, 100.0, 100.0];
    let w = widths(&sticks, &fold);
    // 300 + 80 + 120 + 50 = 550 in all.
    let all = fit(&w, 550.0);
    assert_eq!(all.sticks, Sticks::All);
    assert!(all.head && !all.size_short);
    // Two sticks and the fold take 540; one and the fold take 440.
    let two = fit(&w, 545.0);
    assert_eq!(two.sticks, Sticks::Folded(2));
    let one = fit(&w, 450.0);
    assert_eq!(one.sticks, Sticks::Folded(1));
    assert!(!one.size_short);
    // Size's name goes before the sticks stand as one pill.
    let short = fit(&w, 390.0);
    assert_eq!(
        short,
        Fit {
            sticks: Sticks::Folded(1),
            size_short: true,
            head: true,
            aids_short: false,
            aids_kept: 0,
            samples_in_more: false,
        }
    );
    let alone = fit(&w, 320.0);
    assert_eq!(
        alone,
        Fit {
            sticks: Sticks::Alone,
            size_short: true,
            head: true,
            aids_short: false,
            aids_kept: 0,
            samples_in_more: false,
        }
    );
    let narrowest = fit(&w, 100.0);
    assert_eq!(
        narrowest,
        Fit {
            sticks: Sticks::AloneShort,
            size_short: true,
            head: false,
            aids_short: false,
            aids_kept: 0,
            samples_in_more: false,
        }
    );
}

/// No sticks, Samples 80, Size 120 (60 alone), the name 50, and two aids: "Use a sample" 110 (70
/// reading "Sample") and the step's main press 100 (60); More 60, 90 reading the mode's name.
fn aided<'a>(aids: &'a [(f32, f32)], fold: &'a dyn Fn(usize, bool) -> f32) -> Widths<'a> {
    Widths {
        head: 50.0,
        sticks: &[],
        fold,
        fixed: 80.0,
        die: 0.0,
        size: 120.0,
        size_short: 60.0,
        aids,
        main: Some(1),
        more: Some((60.0, 90.0)),
    }
}

/// Invariant: A narrowing strip with a screen's aids gives up, in turn, Size's name, the aids' long words, the aids other than the main press (into More), Samples (into More), and the mode's name, after which More reads the mode's name; the main press keeps its place throughout.
/// Regression: A narrow window drops an aid, or the step's main press goes into More, or the aids go into More while they could still read their short words.
/// Owner: kit
#[test]
fn a_narrow_strip_sheds_its_aids_into_more_keeping_the_main_press() {
    let aids = [(110.0, 70.0), (100.0, 60.0)];
    let w = aided(&aids, &fold);
    // 50 + 80 + 120 + 210 = 460 in all, More not standing.
    let all = fit(&w, 460.0);
    assert!(!all.size_short && !all.aids_short && all.aids_kept == 1);
    assert!(!w.folds(all));
    let size = fit(&w, 400.0);
    assert!(size.size_short && !size.aids_short);
    // Short words: 50 + 80 + 60 + 130 = 320.
    let short = fit(&w, 350.0);
    assert!(short.aids_short && short.aids_kept == 1);
    // The sample aid into More: 50 + 80 + 60 + 60 + 60 = 310.
    let more = fit(&w, 315.0);
    assert_eq!(more.aids_kept, 0);
    assert!(!more.samples_in_more && more.head && w.folds(more));
    assert!(more.keeps(1, w.main) && !more.keeps(0, w.main));
    // Samples into More: 50 + 60 + 60 + 60 = 230.
    let samples = fit(&w, 240.0);
    assert!(samples.samples_in_more && samples.head);
    // Last the name goes, and More reads it: 60 + 60 + 90.
    let narrowest = fit(&w, 100.0);
    assert!(!narrowest.head && narrowest.keeps(1, w.main));
    assert!((w.of(narrowest) - 210.0).abs() < f32::EPSILON);
}

/// Invariant: A screen's aids stand in the strip as presses of their own after Size, and More stands only where an aid or Samples is in it.
/// Regression: The aids handed to the strip are not drawn, or More stands empty on a wide window.
/// Owner: kit
#[test]
fn a_screens_aids_stand_in_the_strip() {
    let one = |label: &'static str, press: u8| ButtonModel {
        label: Shown::plain(label),
        style: Style::Tonal,
        offered: Offered::Yes(P(press)),
        chosen: false,
        icon: None,
    };
    let aid = |label: &'static str, press: u8, main: bool| AidButton {
        button: one(label, press),
        short: Shown::plain("Sample"),
        main,
    };
    let m = StripModel {
        head: Shown::plain("Practice"),
        sticks: Vec::new(),
        marks: Vec::new(),
        fold: None,
        controls: vec![one("Samples", 1)],
        size: one("Size", 3),
        size_short: one("Size", 3),
        menu: Vec::new(),
        menu_at_fold: false,
        scroll: 0,
        pan: Box::new(|_| P(2)),
        scroll_key: 0,
        menu_open: false,
        menu_away: None,
        focus: true,
        drop: false,
        aids: AidsModel {
            buttons: vec![aid("Use a sample", 5, false), aid("Next", 6, true)],
            lines: Vec::new(),
            more: Some(one("More", 7)),
            more_drawn: false,
            ..AidsModel::none()
        },
    };
    let mut c = canvas_sized(160, (1280, 480));
    let pointer = at_rest(None);
    let mut motion = MotionStore::new();
    let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut motion, &pointer, false);
    draw(&m, &mut ui);
    let out = ui.finish();
    let presses: Vec<u8> = out.hits.iter().map(|h| h.press.0).collect();
    assert!(presses.contains(&5) && presses.contains(&6), "{presses:?}");
    assert!(!presses.contains(&7), "More stands empty: {presses:?}");
}

/// Invariant: Where the strip is too narrow for them, the aids other than the step's main press and Samples are in More's menu and can be pressed there.
/// Regression: An aid or Samples that left the strip is in no menu, so a narrow window cannot reach it.
/// Owner: kit
#[test]
fn what_leaves_a_narrow_strip_is_pressed_in_mores_menu() {
    let one = |label: &'static str, press: u8| ButtonModel {
        label: Shown::plain(label),
        style: Style::Tonal,
        offered: Offered::Yes(P(press)),
        chosen: false,
        icon: None,
    };
    let aid = |label: &'static str, press: u8, main: bool| AidButton {
        button: one(label, press),
        short: Shown::plain("Sample"),
        main,
    };
    let presses = |open: bool| {
        let m = StripModel {
            head: Shown::plain("Practice"),
            sticks: Vec::new(),
            marks: Vec::new(),
            fold: None,
            controls: vec![one("Samples", 1)],
            size: one("Size", 3),
            size_short: one("Size", 3),
            menu: Vec::new(),
            menu_at_fold: false,
            scroll: 0,
            pan: Box::new(|_| P(2)),
            scroll_key: 0,
            menu_open: open,
            menu_away: Some(P(9)),
            focus: true,
            drop: false,
            aids: AidsModel {
                buttons: vec![aid("Use a sample", 5, false), aid("Next", 6, true)],
                lines: Vec::new(),
                more: Some(one("More", 7)),
                more_drawn: open,
                ..AidsModel::none()
            },
        };
        let mut c = canvas_sized(160, (300, 480));
        let pointer = at_rest(None);
        let mut motion = MotionStore::new();
        let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut motion, &pointer, false);
        draw(&m, &mut ui);
        let out = ui.finish();
        out.hits.iter().map(|h| h.press.0).collect::<Vec<u8>>()
    };
    let shut = presses(false);
    assert!(shut.contains(&6) && shut.contains(&7), "{shut:?}");
    assert!(!shut.contains(&5) && !shut.contains(&1), "{shut:?}");
    let open = presses(true);
    assert!(open.contains(&5) && open.contains(&1), "{open:?}");
}

/// Invariant: Where the computer's die leaves a narrow strip no room for More, the row scrolls to it: the arrow takes a press, and the row at its end draws More.
/// Regression: The die's width fell out of the row's once Samples had gone into More, so the row ran off the window with no arrow and More could not be reached.
/// Owner: kit
#[test]
fn a_narrow_strip_with_the_die_scrolls_to_more() {
    let one = |label: &'static str, press: u8| ButtonModel {
        label: Shown::plain(label),
        style: Style::Tonal,
        offered: Offered::Yes(P(press)),
        chosen: false,
        icon: None,
    };
    let presses = |scroll: u16| {
        let m = StripModel {
            head: Shown::plain("Practice"),
            sticks: Vec::new(),
            marks: Vec::new(),
            fold: None,
            controls: vec![one("Samples", 1)],
            size: one("Size", 3),
            size_short: one("Size", 3),
            menu: Vec::new(),
            menu_at_fold: false,
            scroll,
            pan: Box::new(|_| P(2)),
            scroll_key: u32::from(scroll > 0),
            menu_open: false,
            menu_away: None,
            focus: true,
            drop: false,
            aids: AidsModel {
                buttons: vec![AidButton {
                    button: one("Roll", 6),
                    short: Shown::plain("Roll"),
                    main: true,
                }],
                more: Some(one("More", 7)),
                die: Some(DieModel {
                    face: 3,
                    tumble: None,
                }),
                rolls: Some(one("Rolls per click", 8)),
                ..AidsModel::none()
            },
        };
        let mut c = canvas_sized(160, (360, 480));
        let pointer = at_rest(None);
        let mut motion = MotionStore::new();
        let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut motion, &pointer, false);
        draw(&m, &mut ui);
        let out = ui.finish();
        out.hits.iter().map(|h| h.press.0).collect::<Vec<u8>>()
    };
    let rest = presses(0);
    assert!(rest.contains(&2) && !rest.contains(&7), "{rest:?}");
    let end = presses(u16::MAX);
    assert!(end.contains(&2) && end.contains(&7), "{end:?}");
}
