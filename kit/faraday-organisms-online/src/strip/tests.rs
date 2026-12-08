//! The strip's shedding at a narrow window: the order Faraday Demo's host gave controls up.

use super::fit::{Fit, Sticks, Widths, fit};
use super::{StripModel, draw};
use faraday_atoms::motion::MotionStore;
use faraday_atoms::ui::testing::{P, at_rest, canvas_sized, page, pixel};
use faraday_atoms::{Offered, Shown, Style, Theme, Ui, button::ButtonModel};

/// Three sticks of 100, a fold pill of 90 (80 reading "Sticks"), Samples 80, Size 120 (60 alone),
/// the name 50.
fn widths<'a>(sticks: &'a [f32], fold: &'a dyn Fn(usize, bool) -> f32) -> Widths<'a> {
    Widths {
        head: 50.0,
        sticks,
        fold,
        fixed: 80.0,
        size: 120.0,
        size_short: 60.0,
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
            head: true
        }
    );
    let alone = fit(&w, 320.0);
    assert_eq!(
        alone,
        Fit {
            sticks: Sticks::Alone,
            size_short: true,
            head: true
        }
    );
    let narrowest = fit(&w, 100.0);
    assert_eq!(
        narrowest,
        Fit {
            sticks: Sticks::AloneShort,
            size_short: true,
            head: false
        }
    );
}

/// Invariant: The strip stands along the window's foot in the app's inverse surface, in every theme mode, and the window above it is left alone.
/// Regression: The strip is drawn on the app's own surface, so it reads as part of the app, or it covers the window above its band.
/// Owner: kit
#[test]
fn the_strip_stands_on_the_apps_inverse_surface() {
    let luma =
        |(r, g, b): (u8, u8, u8)| 299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b);
    for theme in Theme::all() {
        let mut c = canvas_sized(160, (640, 480));
        let pointer = at_rest(None);
        let mut motion = MotionStore::new();
        let one = |label: &'static str| ButtonModel {
            label: Shown::plain(label),
            style: Style::Tonal,
            offered: Offered::Yes(P(1)),
            chosen: false,
            icon: None,
        };
        let m = StripModel {
            head: Shown::plain("Practice"),
            sticks: Vec::new(),
            marks: Vec::new(),
            fold: None,
            controls: vec![one("Samples")],
            size: one("Size"),
            size_short: one("Size"),
            menu: Vec::new(),
            menu_at_fold: false,
            scroll: 0,
            pan: |_| P(2),
            scroll_key: 0,
            menu_open: false,
            menu_away: None,
            focus: true,
            drop: false,
        };
        {
            let mut ui = Ui::new(&mut c, theme, 1.0, &mut motion, &pointer, false);
            ui.clear(page());
        }
        let window = pixel(&c, 20, 10);
        {
            let mut ui = Ui::new(&mut c, theme, 1.0, &mut motion, &pointer, false);
            draw(&m, &mut ui);
        }
        let want = pixel(&c, 20, 478);
        assert_ne!(
            want, window,
            "{theme:?}: the strip stands apart from the window"
        );
        // Inverse: dark on a light window, light on a dark one.
        assert_eq!(
            luma(want) < luma(window),
            theme.mode.id() == "light",
            "{theme:?}: the strip is the window's inverse"
        );
        let band = (0..480usize)
            .rev()
            .take_while(|&y| pixel(&c, 20, y) == want)
            .count();
        assert!(
            band > 0 && band < 240,
            "the strip is a band at the foot, not the window: {band} rows"
        );
        assert_eq!(pixel(&c, 20, 479 - band - 10), window);
        assert_eq!(pixel(&c, 20, 10), window);
    }
}
