//! Rotation on a panel the shell can turn: the choice turns the screen, and a kept choice turns it at start.

use faraday_kernel::settings::Choice;
use faraday_port::Order;
use faraday_port::values::Orientation;

use super::{Input, Kit, Press, Run, settings_page, settings_row};

pub(super) fn rotation(o: Orientation) -> Press {
    Press::Settings(faraday_settings::Press::Choose(Choice::Rotation(o)))
}

/// Whether the drawn controls reach farther down than across: the screen is portrait.
pub(super) fn portrait(run: &mut Run) -> bool {
    let hits = run.runtime.hits();
    let across = hits.iter().map(|h| h.rect.x + h.rect.w).max().unwrap_or(0);
    let down = hits.iter().map(|h| h.rect.y + h.rect.h).max().unwrap_or(0);
    across < down
}

/// Wheels the page until the control is drawn whole, as a person scrolls to a segment cut by the
/// screen's foot.
pub(super) fn in_view(run: &mut Run, press: &Press) {
    for _ in 0..40 {
        let whole = run
            .runtime
            .hits()
            .iter()
            .any(|h| h.press == *press && h.rect.h >= 40);
        if whole {
            // The scroll's glide ends before the touch, or the touch would catch it.
            for _ in 0..10 {
                run.fixtures.advance(100);
                run.settle();
            }
            return;
        }
        for x in [240, 900] {
            run.input(Input::Wheel {
                at: faraday_port::values::Point { x, y: 320 },
                dx: 0,
                dy: 40,
            });
        }
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
}

fn turns(run: &Run) -> Vec<Orientation> {
    run.fixtures
        .orders()
        .iter()
        .filter_map(|o| match o {
            Order::Turn(o) => Some(*o),
            _ => None,
        })
        .collect()
}

/// Invariant: Pressing a Rotation segment turns the shell's screen at once, to the chosen orientation and back, and Settings stays on screen.
/// Regression: The choice was only saved: no `Order::Turn` was sent, so the screen stayed as it was until the next start.
/// Owner: app
#[test]
fn choosing_rotation_turns_the_screen_and_keeps_settings() {
    let mut run = Run::start_at(1024, 600, 170);
    run.touch(&settings_row());
    assert!(!portrait(&mut run), "a panel starts landscape");
    in_view(&mut run, &rotation(Orientation::Portrait));
    run.touch(&rotation(Orientation::Portrait));
    assert_eq!(turns(&run), [Orientation::Portrait]);
    assert!(portrait(&mut run), "the screen turned");
    assert_eq!(run.page(), settings_page());
    in_view(&mut run, &rotation(Orientation::Landscape));
    run.touch(&rotation(Orientation::Landscape));
    assert!(!portrait(&mut run), "and back");
    assert_eq!(run.page(), settings_page());
    assert_eq!(turns(&run), [Orientation::Portrait, Orientation::Landscape]);
}

/// Invariant: A kept Rotation of Portrait on the boot stick turns the screen once at start, with no press, and a start with none kept sends no turn.
/// Regression: The kept choice was applied only to the setting, so a portrait choice came up landscape at every start.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn a_kept_portrait_turns_the_screen_at_start() {
    let dir = std::env::temp_dir().join(format!("device-product-rotation-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("boot")).expect("the kit folder");
    let kit = Kit(dir);
    std::fs::write(
        kit.0.join("boot").join("faraday-settings.txt"),
        "faraday-settings 1\nrotation=portrait\n",
    )
    .expect("the settings file");
    let mut run = Run::start_kit(&kit.0, 1024, 600, 170);
    assert_eq!(turns(&run), [Orientation::Portrait]);
    assert!(portrait(&mut run), "portrait before any press");

    let none = Run::start_at(1024, 600, 170);
    assert!(turns(&none).is_empty());
}
