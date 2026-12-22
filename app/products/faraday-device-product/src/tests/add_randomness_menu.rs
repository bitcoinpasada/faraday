//! The small panel's ⋮ row Add randomness, on a step whose press draws the system's randomness.

#![cfg(test)]

use faraday_backup_flow::Entry;

use super::Run;
use super::backup_flow_make::{at_the_vaults_card, forward, type_in};
use super::backup_flow_way_in::{backup_flow_page, drawn};
use crate::{AppPress, Press};

/// The ?, which goes into the menu beside the row.
fn guide(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Guide(_)))
    )
}

/// The ⋮ row.
pub(super) fn add_randomness() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::AddRandomness))
}

/// The ⋮ pressed, its menu up.
pub(super) fn open_menu(run: &mut Run) {
    run.touch(&Press::App(AppPress::More));
    run.rest();
}

/// Add randomness pressed in the ⋮ and left by Back.
pub(super) fn there_and_back(run: &mut Run) {
    let from = run.page();
    open_menu(run);
    run.touch(&add_randomness());
    run.rest();
    assert_ne!(run.page(), from, "Add randomness opened: {:?}", run.texts());
    run.touch(&Press::App(AppPress::Back));
    run.rest();
    assert_eq!(run.page(), from, "Back returns: {:?}", run.texts());
}

/// Invariant: On the Pi's panel the ⋮ of a Make card whose press draws the system's randomness offers Add randomness, with the ? beside it, and Back from it returns to the card with what was typed; a card that draws nothing offers none.
/// Regression: The row was missing, so a person on the small panel could not add their own randomness to what the press was about to draw.
/// Owner: app
#[test]
fn a_make_cards_menu_adds_randomness_and_keeps_the_name() {
    let mut run =
        at_the_vaults_card(faraday_backup_flow::test_support::kept_secure_boot_at_vaults());
    run.watch_text();
    assert_eq!(run.page(), backup_flow_page());
    open_menu(&mut run);
    assert!(
        !run.draws_where(|p| *p == add_randomness()),
        "the Vaults card draws nothing: {:?}",
        run.texts()
    );
    run.touch(&Press::App(AppPress::Back));
    run.rest();
    super::secure_boot_keys::unlock(&mut run);
    forward(&mut run);
    type_in(&mut run, Entry::Name, "Ann");
    assert!(!run.draws_where(guide), "the ? left the bar");
    open_menu(&mut run);
    assert!(
        run.draws_where(guide),
        "and is in the menu: {:?}",
        run.texts()
    );
    run.touch(&Press::App(AppPress::Back));
    run.rest();
    there_and_back(&mut run);
    assert!(drawn(&run, "Ann"), "the name stands: {:?}", run.texts());
}
