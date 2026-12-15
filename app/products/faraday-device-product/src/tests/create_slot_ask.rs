//! Make a new wallet's making on a multisig slot, as a person leaves it for another slot on the
//! device: another slot opened over rolls asks first, Keep going (or Back) keeps the rolls, and
//! Discard wipes them and opens the slot pressed.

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

/// Invariant: Opening another slot over a making with rolls in asks "Discard this key?": Keep going and Back each leave the rolls on Key 2; Discard wipes them and opens Key 1. With nothing rolled the slot opens without asking.
/// Regression: Change on another slot dropped the rolls on the card without asking (`main`'s Discard sheet over New key's second press).
/// Owner: app
#[test]
fn another_slot_opened_over_rolls_asks_before_they_go() {
    let s = &faraday_strings::EN;
    let mut run = key_2_making();
    let roll = create_press(C::Making(M::Roll(3)));
    for _ in 0..4 {
        run.touch(&roll);
        run.rest();
    }
    let change = create_press(C::SlotPick(0));
    choices(&mut run);
    run.touch(&change);
    run.rest();
    assert!(asking(&run), "Change on Key 1 asks first");
    assert!(
        run.texts()
            .iter()
            .any(|t| t.contains(s.flow_cancel_key_title)),
        "{:?}",
        run.texts()
    );
    run.touch(&create_press(C::MakingKeep));
    run.rest();
    assert!(!asking(&run));
    card(&mut run);
    run.scroll_to(&roll);
    assert!(has(&run, &roll), "Keep going leaves Key 2's making");
    choices(&mut run);
    run.touch(&change);
    run.rest();
    assert!(asking(&run), "it asks again");
    run.input(Input::Back);
    run.rest();
    assert!(
        !asking(&run),
        "Back puts the question away as Keep going does"
    );
    card(&mut run);
    run.scroll_to(&roll);
    assert!(has(&run, &roll), "the rolls stay");
    choices(&mut run);
    run.touch(&change);
    run.rest();
    run.touch(&create_press(C::MakingDiscard));
    run.rest();
    assert!(!asking(&run));
    card(&mut run);
    run.scroll_to(&roll);
    assert!(!has(&run, &roll), "Key 2's making is gone");
    // Key 1, opened, offers its ways again; New words there opens a fresh making with no ask.
    let words_1 = create_press(C::KeyOnCard(0));
    run.scroll_to(&words_1);
    assert!(has(&run, &words_1), "Key 1 is open with its ways");
    run.touch(&words_1);
    run.rest();
    assert!(!asking(&run), "nothing rolled: no question");
}
