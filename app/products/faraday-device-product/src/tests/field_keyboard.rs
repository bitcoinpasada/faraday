//! A press on a text field brings the on-screen keyboard up on the Pi's panel, which has no other
//! way to type, on each page and sheet with a field outside Add a key.

#![cfg(test)]

use faraday_kernel::Tool;
use faraday_pass_field::{Press as Pass, Which};
use faraday_port::event::{Input, Key, KeyBy, Typed};
use faraday_seed_checks::{Field, Press as Seed};
use faraday_seeds::Press as Sheet;

use super::home_scan::{seed_sheet, seed_sheet_up, seeds};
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

/// Invariant: On the Pi's panel a press on Sweep a key's field, left with Escape, on a seed sheet's passphrase box, and on Check a seed's account path each brings the on-screen keyboard up, and its keys type into that field.
/// Regression: The press left the keyboard down, so on a panel with no other keyboard nothing could be typed there (main 23e467c86, 77649ed0e, e3e249aaf).
/// Owner: app
#[test]
fn a_press_on_a_field_brings_the_keyboard_up_on_the_pi() {
    let mut run = Run::start();
    run.watch_text();
    open_keys_page(&mut run, Tool::Sweep);
    run.rest();
    run.input(Input::Key(Key::Escape));
    run.rest();
    rises(
        &mut run,
        seed_sheet(|s| *s == Sheet::SweepField),
        seed_sheet(|s| matches!(s, Sheet::SweepKey(t) if five(t))),
    );
    assert!(
        run.texts().iter().any(|t| t == "\u{2022}"),
        "the key is in the field: {:?}",
        run.texts()
    );

    let (code, title, ..) = &seeds()[0];
    let mut run = seed_sheet_up((480, 640, 286), code, title);
    run.bring_where(seed_sheet(|s| *s == Sheet::AddPass));
    run.rest();
    run.bring_where(seed_sheet(
        |s| matches!(s, Sheet::Pass(Pass::Box(w) | Pass::At(w, _)) if *w == Which::First),
    ));
    run.rest();
    run.touch_where(seed_sheet(|s| matches!(s, Sheet::PassKey(t) if five(t))));
    run.rest();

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
