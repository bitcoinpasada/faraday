//! Make a new wallet's making on a multisig slot, as a person leaves it for another slot on the
//! device: another slot opened over rolls asks first, and Back keeps the rolls.

#![cfg(test)]

use faraday_create::{NewKind, Press as C};
use faraday_key_making::Press as M;
use faraday_port::event::Input;
use faraday_present::Pressed as _;

use super::{Run, create_press, has};
use crate::{AppPress, Press};

/// A 2-of-3 multisig on Keys on the small panel, Key 1 left for someone else and Key 2's making
/// opened by New words with 12 words chosen.
fn key_2_making() -> Run {
    let mut run = Run::start_at(480, 640, 286);
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    run.touch(&create_press(C::Vault(
        faraday_present::vault_first::VaultPress::No,
    )));
    run.rest();
    run.touch(&create_press(C::Kind(NewKind::Multi.index())));
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run.touch(&create_press(C::SlotLater(0)));
    run.rest();
    run.touch(&create_press(C::KeyOnCard(1)));
    run.rest();
    run.touch(&create_press(C::Making(M::Words(12))));
    run.rest();
    run
}

/// Your choices opened where the small panel folds them away: Key 1's row is drawn there.
fn choices(run: &mut Run) {
    let change = create_press(C::SlotPick(0));
    if !has(run, &change) {
        run.touch_where(|p| p.kind() == "faraday-present.ChoicesOpen");
        run.rest();
    }
}

/// Your choices put away where it stands over the card, so the card is drawn.
fn card(run: &mut Run) {
    if run.draws_where(|p| p.kind() == "faraday-present.ChoicesClose") {
        run.touch_where(|p| p.kind() == "faraday-present.ChoicesClose");
        run.rest();
    }
}

fn asking(run: &Run) -> bool {
    has(run, &create_press(C::MakingDiscard))
}

/// Invariant: Another slot opened over a making with rolls in asks "Discard this key?", and Back puts the question away with the rolls left on Key 2.
/// Regression: Back over the question leaves the step or drops the rolls, so a slot pressed by mistake costs every roll.
/// Owner: app
#[test]
fn back_over_discard_this_key_keeps_the_rolls() {
    let mut run = key_2_making();
    let roll = create_press(C::Making(M::Roll(3)));
    for _ in 0..4 {
        run.touch(&roll);
        run.rest();
    }
    choices(&mut run);
    run.touch(&create_press(C::SlotPick(0)));
    run.rest();
    assert!(asking(&run), "another slot asks first");
    run.input(Input::Back);
    run.rest();
    assert!(!asking(&run), "Back puts the question away");
    card(&mut run);
    assert!(
        run.page_lines().iter().any(|t| t.starts_with("4 of ")),
        "the rolls stay: {:?}",
        run.page_lines()
    );
}
