//! Shift on the on-screen keyboard: one letter and it is off, it does not follow the person to
//! another page, and on the address keyboard it stays.

#![cfg(test)]

use faraday_kernel::Tool;
use faraday_lightning::{LightningPress, NodeSource};
use faraday_pass_field::Press as Pass;
use faraday_port::event::{Key, KeyBy};
use faraday_present::{FlowPress, Pressed as _};
use faraday_seed_checks::{Field, Press as Seed};

use super::{Run, at_seed_pass, lightning_press, seed_press, tools_tile};
use crate::{AppPress, Press};

/// The passphrase keyboard's key `c`, as drawn now.
fn key(c: char) -> impl Fn(&Press) -> bool {
    seed_press(move |p| {
        matches!(p, Seed::Key(Field::Pass, t) if t.by == KeyBy::Screen && t.key == Key::Char(c))
    })
}

/// Invariant: On the on-screen keyboard Shift makes one letter a capital: a passphrase typed with Shift and two letters is a capital then a small one.
/// Regression: Shift stayed on until pressed again, so every letter after it was a capital in a field drawn as dots, and the key made was another one.
/// Owner: app
#[test]
fn shift_makes_one_capital_letter() {
    let mut run = at_seed_pass();
    run.touch(&Press::App(AppPress::Shift));
    run.rest();
    run.touch_where(key('A'));
    run.rest();
    assert!(
        run.draws_where(key('a')) && !run.draws_where(key('A')),
        "Shift is off after the letter"
    );
    run.touch_where(key('a'));
    run.rest();
    run.bring_where(seed_press(|p| matches!(p, Seed::Pass(Pass::Eye))));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "Aa"),
        "the passphrase shown: {:?}",
        run.texts()
    );
}

/// The Check an address field's key `c`, as drawn now.
fn address_key(c: char) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Check(FlowPress::Own(faraday_addresses::CheckPress::Key(t)))
        ))) if t.by == KeyBy::Screen && t.key == Key::Char(c))
    }
}

/// The words field's key `c`, as drawn now.
fn word_key(c: char) -> impl Fn(&Press) -> bool {
    lightning_press(move |p| {
        matches!(p, FlowPress::Own(LightningPress::WordsKey(t))
            if t.by == KeyBy::Screen && t.key == Key::Char(c))
    })
}

/// Lightning node opened by its tile on Tools, and Core Lightning picked: the words field's
/// keyboard comes up.
fn at_node_words(run: &mut Run) {
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(Tool::LightningNode),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    run.bring_where(lightning_press(|p| {
        matches!(
            p,
            FlowPress::Own(LightningPress::Pick(NodeSource::CoreLightning))
        )
    }));
    run.rest();
}

/// Invariant: A page left takes Shift with it: the next field's keyboard comes up in small letters.
/// Regression: Shift pressed on one page stayed on, so the first letter typed on another was a capital.
/// Owner: app
#[test]
fn shift_stays_behind_on_the_page_left() {
    let mut run = Run::start();
    run.watch_text();
    tools_tile(&mut run, Tool::LightningNode);
    run.bring_where(lightning_press(|p| {
        matches!(
            p,
            FlowPress::Own(LightningPress::Pick(NodeSource::CoreLightning))
        )
    }));
    run.rest();
    run.touch(&Press::App(AppPress::Shift));
    run.rest();
    assert!(run.draws_where(word_key('Q')), "Shift gives capitals");
    // Back to Tools (the flow's step, then the page), and Lightning node again.
    for _ in 0..2 {
        run.touch_where(|p| p.kind() == "faraday-present.Back");
        run.rest();
    }
    at_node_words(&mut run);
    assert!(
        run.draws_where(word_key('q')) && !run.draws_where(word_key('Q')),
        "small letters again: {:?}",
        run.texts()
    );
}

/// Invariant: On the address keyboard Shift, which there brings base58's letters, stays on after a letter: on Check an address two letters are typed on that layer with one press of Shift.
/// Regression: Check an address raised no keyboard on the Pi's panel, so no address could be typed there; Shift going off after a letter would take the base58 layer back at each one.
/// Owner: app
#[test]
fn the_address_keyboards_shift_stays_on() {
    let mut run = Run::start();
    run.watch_text();
    tools_tile(&mut run, Tool::CheckAddress);
    run.touch(&Press::App(AppPress::Shift));
    run.rest();
    for _ in 0..2 {
        run.touch_where(address_key('m'));
        run.rest();
    }
    assert!(
        run.texts().iter().any(|t| t == "mm"),
        "the letters are in the field: {:?}",
        run.texts()
    );
    // Only the base58 layer has the key that swaps its case.
    assert!(
        run.draws_where(|p| *p == Press::App(AppPress::Symbols)),
        "Shift is still on"
    );
}
