//! The small panel's Hide keyboard and Show keyboard, and Explore's path box, whose keyboard
//! comes up by them alone.

#![cfg(test)]

use faraday_kernel::Tool;
use faraday_pass_field::{Press as Pass, Which};
use faraday_port::event::{Key, KeyBy};
use faraday_seed_checks::{Field, Press as Seed};

use super::{ORDINARY, Run, at_seed_pass, open_keys_page, seed_press, with_typed};
use crate::{AppPress, Press};

/// The passphrase keyboard's key `a`.
fn a_key(p: &Press) -> bool {
    seed_press(
        |p| matches!(p, Seed::Key(Field::Pass, t) if t.by == KeyBy::Screen && t.key == Key::Char('a')),
    )(p)
}

/// Presses Show or Hide keyboard: the bar's button, or the ⋮'s row where it went in there.
fn press_tool(run: &mut Run, press: AppPress) {
    let press = Press::App(press);
    if !run.draws_where(|p| *p == press) {
        run.touch(&Press::App(AppPress::More));
        run.rest();
    }
    run.touch(&press);
    run.rest();
}

/// Invariant: On the Pi's panel Hide keyboard puts a field's keyboard down until the field is pressed again.
/// Regression: The keyboard a field raised could not be put away, so it stood over what was under it until the page was left.
/// Owner: app
#[test]
fn hide_keyboard_puts_it_down_until_the_field_is_pressed() {
    let mut run = at_seed_pass();
    assert!(run.draws_where(a_key), "up with the field");
    press_tool(&mut run, AppPress::KeyboardHide);
    assert!(!run.draws_where(a_key), "hidden: {:?}", run.texts());
    run.bring_where(seed_press(|p| {
        matches!(p, Seed::Pass(Pass::Box(Which::First)))
    }));
    run.rest();
    assert!(run.draws_where(a_key), "the field brings it back");
    press_tool(&mut run, AppPress::KeyboardHide);
    press_tool(&mut run, AppPress::KeyboardShow);
    assert!(run.draws_where(a_key), "and so does Show keyboard");
}

/// The path keyboard's key `7` on Explore.
fn path_key(p: &Press) -> bool {
    matches!(p, Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(
            faraday_addresses::ExplorePress::PathKey(t)
        ))
    ))) if t.by == KeyBy::Screen && t.key == Key::Char('7'))
}

/// Invariant: On the Pi's panel Explore's path box raises no keyboard by itself; Show keyboard brings the path keyboard up and its keys type into the box.
/// Regression: The path box was off the typing route, so no keyboard could be brought up and no path typed on a panel with no other keyboard.
/// Owner: app
#[test]
fn explores_path_keyboard_comes_up_by_show_keyboard() {
    let mut run = with_typed(ORDINARY);
    run.watch_text();
    open_keys_page(&mut run, Tool::Explore);
    run.rest();
    assert!(!run.draws_where(path_key), "down: {:?}", run.texts());
    press_tool(&mut run, AppPress::KeyboardShow);
    assert!(run.draws_where(path_key), "up: {:?}", run.texts());
    let before = run.texts();
    run.touch_where(path_key);
    run.rest();
    assert!(
        run.texts()
            .iter()
            .any(|t| t.ends_with('7') && !before.contains(t)),
        "the path took the key: {:?}",
        run.texts()
    );
}
