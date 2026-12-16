//! A press on a text field brings the on-screen keyboard up on the Pi's panel, which has no other
//! way to type, on the sheets and pages with a field outside Add a key.

#![cfg(test)]

use faraday_kernel::Tool;
use faraday_pass_field::{Press as Pass, Which};
use faraday_port::event::{Input, Key, KeyBy, Typed};
use faraday_present::Pressed as _;
use faraday_seed_checks::{Field, Press as Seed};
use faraday_seeds::Press as Sheet;

use super::home_scan::{seed_sheet, seeds};
use super::{Run, at_seed_pass, keys_of, open_keys_page, seed_continue, seed_osk, seed_press};
use crate::Press;

/// The on-screen keyboard's `5`, which every field here takes.
fn five(t: &Typed) -> bool {
    t.by == KeyBy::Screen && t.key == Key::Char('5')
}

/// `field` pressed: no key of the keyboard (`osk`) was drawn before, and its 5 types after.
fn rises(run: &mut Run, field: impl Fn(&Press) -> bool, osk: impl Fn(&Press) -> bool) {
    assert!(!run.draws_where(&osk), "down before: {:?}", run.texts());
    run.bring_where(field);
    run.rest();
    assert!(run.draws_where(&osk), "up after: {:?}", run.texts());
    run.touch_where(&osk);
    run.rest();
}

/// Invariant: On the Pi's panel Sweep a key's field when its sheet opens, Add a passphrase on a seed sheet, and a press on Check a seed's account path, left with Escape, each bring the on-screen keyboard up, and its keys type into that field.
/// Regression: The press left the keyboard down, so on a panel with no other keyboard nothing could be typed there (main 23e467c86, 77649ed0e, e3e249aaf).
/// Owner: app
#[test]
fn a_press_on_a_field_brings_the_keyboard_up_on_the_pi() {
    // The Sweep tile opens the sheet with its field taking the keys: the keyboard is up with it.
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    run.watch_text();
    open_keys_page(&mut run, Tool::Sweep);
    run.rest();
    let osk = seed_sheet(|s| matches!(s, Sheet::SweepKey(t) if five(t)));
    assert!(
        run.draws_where(&osk),
        "up with the field: {:?}",
        run.texts()
    );
    run.touch_where(&osk);
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "\u{2022}"),
        "the key is in the field: {:?}",
        run.texts()
    );

    // The Pi's Home has its own Scan; the seed read opens the sheet.
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    run.watch_text();
    run.touch_where(|p| p.kind() == "faraday-home.Scan");
    run.rest();
    run.fixtures.camera_sees_qr(&seeds()[0].0);
    run.rest();
    run.bring_where(seed_sheet(|s| *s == Sheet::AddPass));
    run.rest();
    // Add a passphrase puts the keys in the first box.
    let osk = seed_sheet(|s| matches!(s, Sheet::PassKey(t) if five(t)));
    assert!(run.draws_where(&osk), "up with the box: {:?}", run.texts());
    run.touch_where(&osk);
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "\u{2022}"),
        "a character is in the box: {:?}",
        run.texts()
    );

    let mut run = at_seed_pass();
    keys_of(&mut run, "5");
    run.bring_where(seed_press(|p| matches!(p, Seed::Pass(Pass::Eye))));
    run.bring_where(seed_press(|p| {
        matches!(p, Seed::Pass(Pass::Box(Which::Again)))
    }));
    keys_of(&mut run, "5");
    run.bring_where(seed_continue());
    run.rest();
    run.bring_where(seed_press(|p| matches!(p, Seed::Other)));
    run.rest();
    // Another path opens its field with the keys in it; Escape leaves the field.
    run.input(Input::Key(Key::Escape));
    run.rest();
    rises(
        &mut run,
        seed_press(|p| matches!(p, Seed::PathField)),
        seed_press(|p| matches!(p, Seed::Key(Field::Path, t) if five(t))),
    );
    assert!(
        run.texts().iter().any(|t| t.contains('5')),
        "the path is typed: {:?}",
        run.texts()
    );
    assert!(run.draws_where(seed_osk(Field::Path)));
}

/// Invariant: The Sweep tile opens the sheet with its field taking the keys, and Escape over the sheet closes it with the key typed erased (a sheet up closes first, the owner's rule of 2026-12-02, where main left the field first).
/// Regression: The field did not take the keys as the sheet opened, and Escape left a half-typed private key on a sheet that stayed up.
/// Owner: app
#[test]
fn the_sweep_field_takes_the_keys_and_escape_closes_the_sheet() {
    let mut run = Run::start_at(1280, 800, 96);
    run.watch_text();
    open_keys_page(&mut run, Tool::Sweep);
    run.rest();
    let sheet_up = |run: &Run| run.draws_where(seed_sheet(|s| *s == Sheet::SweepDone));
    assert!(sheet_up(&run), "the sheet is up: {:?}", run.texts());
    keys_of(&mut run, "5");
    assert!(
        run.texts().iter().any(|t| t == "\u{2022}"),
        "the key is in the field: {:?}",
        run.texts()
    );
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(!sheet_up(&run), "Escape closes the sheet");
    open_keys_page(&mut run, Tool::Sweep);
    run.rest();
    assert!(
        !run.texts().iter().any(|t| t == "\u{2022}"),
        "the key typed is gone: {:?}",
        run.texts()
    );
}
