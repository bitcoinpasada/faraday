//! The backup flow's Vaults card for a vault whose passphrase the person does not have, and for a
//! file that is another vault (BACKUP-FLOW §4.3), by presses.

#![cfg(test)]

use faraday_backup_flow::Press as B;
use faraday_backup_flow::test_support::kept_gpg_at_vaults;
use faraday_strings::{EN, fill};

use super::Run;
use super::backup_flow_make::{at_the_vaults_card, is_own, press, unlock};
use super::backup_flow_way_in::{backup_flow_page, drawn};

/// The Vaults card of a plan with one existing vault, a file tried for it and **I do not have its
/// passphrase** pressed.
fn without_its_passphrase() -> Run {
    let mut run = at_the_vaults_card(kept_gpg_at_vaults(1));
    let use_file = is_own(|b| matches!(b, B::UseFile(0, _)));
    run.scroll_where(&use_file);
    run.touch_where(&use_file);
    run.rest();
    press(&mut run, B::NoPassphrase(0));
    run
}

/// Invariant: Under I do not have its passphrase, A new vault beside it makes the plan's vault a new one: its row offers no file to open any more.
/// Regression: With no passphrase for the vault on the stick, the plan had no way on but the same files again.
/// Owner: app
#[test]
fn a_new_vault_beside_it_takes_the_place_of_the_one_with_no_passphrase() {
    let mut run = without_its_passphrase();
    press(&mut run, B::BesideIt(0));
    assert_eq!(run.page(), backup_flow_page());
    assert!(
        !run.draws_where(is_own(|b| matches!(
            b,
            B::UseFile(..) | B::BesideIt(_) | B::AnotherStick(_)
        ))),
        "{:?}",
        run.texts()
    );
}

/// Invariant: Under I do not have its passphrase, Use another stick goes back to Bring in the sticks.
/// Regression: The person had no way to bring in the stick of the vault whose passphrase they do have.
/// Owner: app
#[test]
fn use_another_stick_shows_the_sticks_again() {
    let mut run = without_its_passphrase();
    press(&mut run, B::AnotherStick(0));
    assert_eq!(run.page(), backup_flow_page());
    assert!(
        run.draws_where(is_own(|b| matches!(b, B::Want(_)))),
        "the sticks to bring in: {:?}",
        run.texts()
    );
}

/// Invariant: A file already open as Vault 1, tried for Vault 2, is said not to be Vault 2, and Vault 1 stays open.
/// Regression: Closing the vault found to be another closed one the person had open, with what was changed in it.
/// Owner: app
#[test]
fn a_file_open_as_another_vault_of_the_plan_stays_open() {
    let mut run = at_the_vaults_card(kept_gpg_at_vaults(2));
    unlock(&mut run, 0, 0);
    unlock(&mut run, 1, 0);
    let vault_2 = fill(EN.backup_flow_vault_n, &["2"]);
    let not_it = fill(EN.backup_flow_not_this_vault, &["test.kdbx", &vault_2]);
    assert!(drawn(&run, &not_it), "{:?}", run.texts());
    assert!(
        drawn(&run, EN.backup_flow_unlocked),
        "Vault 1 is open: {:?}",
        run.texts()
    );
}
