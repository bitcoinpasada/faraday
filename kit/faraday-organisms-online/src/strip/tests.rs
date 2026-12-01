//! The strip's shedding at a narrow window: the order Faraday Demo's host gave controls up.

use super::fit::{Fit, Sticks, Widths, fit};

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
