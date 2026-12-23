//! The backup flow's Vaults card for a vault still to be made (BACKUP-FLOW §4.3), by presses:
//! **Make {vault}**, Make a new vault and its one unlock, and the flow's page again; and **A new
//! vault beside it**, under I do not have its passphrase.

#![cfg(test)]

use faraday_backup_flow::Press as B;
use faraday_backup_flow::test_support::{kept_gpg_at_new_vault, kept_gpg_at_vaults};
use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_vault_list::CreatePress;

use super::Run;
use super::backup_flow_make::{at_the_vaults_card, forward, is_own, press};
use super::backup_flow_way_in::{backup_flow_page, drawn};
use super::new_vault::flow as new_vault;
use crate::Press;

const PASS: &str = "correct horse battery";

/// Make {vault} pressed on Vault 1's row: Make a new vault is shown.
fn make_pressed(run: &mut Run) {
    let make = is_own(|b| matches!(b, B::CreateVault(0, _)));
    run.scroll_where(&make);
    run.touch_where(&make);
    run.rest();
    assert_ne!(run.page(), backup_flow_page(), "{:?}", run.texts());
}

/// Invariant: Make Vault 1, on the Vaults card of a plan with a new vault, opens Make a new vault; the vault made and unlocked with its passphrase, the flow is shown again with Vault 1 unlocked, and Continue goes on to the Make card.
/// Regression: A new vault of the plan had no press to make it, so the flow stood on its Vaults card for good.
/// Owner: app
#[test]
fn a_new_vault_of_the_plan_is_made_and_the_flow_goes_on() {
    let mut run = at_the_vaults_card(kept_gpg_at_new_vault());
    make_pressed(&mut run);
    run.type_into(Which::First, PASS);
    run.type_into(Which::Again, PASS);
    run.touch(&new_vault(FlowPress::Own(CreatePress::Pass(
        0,
        PassPress::Eye,
    ))));
    let forward_there = new_vault(FlowPress::continue_hit());
    run.scroll_to(&forward_there);
    run.touch(&forward_there);
    run.rest();
    run.typed(PASS);
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    assert_eq!(run.page(), backup_flow_page(), "{:?}", run.texts());
    assert!(
        drawn(&run, EN.backup_flow_unlocked),
        "Vault 1 is open: {:?}",
        run.texts()
    );
    forward(&mut run);
    assert!(
        run.draws_where(is_own(|b| matches!(b, B::Entry(..) | B::EntryAt(..)))),
        "the Make card: {:?}",
        run.texts()
    );
}

/// Invariant: Under I do not have its passphrase, A new vault beside it makes the plan's vault a new one, whose row then offers Make Vault 1 in place of the files; Make a new vault left by Back shows the flow again with the vault still to be made.
/// Regression: With no passphrase for the vault on the stick, the plan had no way on but the same file again.
/// Owner: app
#[test]
fn a_vault_with_no_passphrase_gives_way_to_a_new_one_beside_it() {
    let mut run = at_the_vaults_card(kept_gpg_at_vaults(1));
    let use_file = is_own(|b| matches!(b, B::UseFile(0, _)));
    run.scroll_where(&use_file);
    run.touch_where(&use_file);
    run.rest();
    press(&mut run, B::NoPassphrase(0));
    press(&mut run, B::BesideIt(0));
    assert!(!run.draws_where(&use_file), "{:?}", run.texts());
    make_pressed(&mut run);
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), backup_flow_page(), "{:?}", run.texts());
    let make = is_own(|b| matches!(b, B::CreateVault(0, _)));
    run.scroll_where(&make);
    assert!(run.draws_where(&make), "{:?}", run.texts());
}
