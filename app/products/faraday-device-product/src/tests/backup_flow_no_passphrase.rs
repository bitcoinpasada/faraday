//! The backup flow's Vaults card for a vault whose passphrase the person does not have, and for a
//! file that is another vault (BACKUP-FLOW §4.3), by presses.

#![cfg(test)]

use faraday_backup_flow::Press as B;
use faraday_backup_flow::test_support::kept_gpg_at_vaults;
use faraday_port::bytes::Bytes;
use faraday_strings::{EN, fill};
use faraday_text::Text;

use super::Run;
use super::backup_flow_make::{at_the_vaults_card, is_own, press, unlock};
use super::backup_flow_way_in::{backup_flow_page, drawn, kept_by, lock_now, started_given};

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

/// The next process after a lock that a plan's Vault 1, unlocked from test.kdbx, was open at: the
/// flow knows Vault 1 by its identifier and has it locked. With `signed`, a transaction signed
/// before the lock still waits to be written into a vault.
fn vault_1_known_and_locked(signed: bool) -> Run {
    let mut run = at_the_vaults_card(kept_gpg_at_vaults(2));
    unlock(&mut run, 0, 0);
    assert!(drawn(&run, EN.backup_flow_unlocked), "{:?}", run.texts());
    lock_now(&mut run);
    let mut carry = kept_by(&run);
    if signed {
        // The carry's entry of what waits: the transaction's hash, one amount, 5000 sat.
        let mut waits = vec![9; 32];
        waits.extend(1u32.to_le_bytes());
        waits.extend(5000u64.to_le_bytes());
        let name = Text::of("vault-seal.signed-amounts");
        carry.kept.push((name, Bytes::new(waits)));
    }
    let next = started_given(carry, Some([7; 32]));
    assert_eq!(next.page(), backup_flow_page(), "{:?}", next.texts());
    next
}

/// Invariant: Vault 1's file, unlocked for Vault 2 while Vault 1 is locked, is said not to be Vault 2 and is closed again, also with a signed transaction waiting for a vault: opening Vault 1 then asks for its passphrase, and a wrong one is refused.
/// Regression: The wrong vault stayed open with its keys, or stayed open once anything had been signed, and the next lock wrote into it.
/// Owner: app
#[test]
fn a_file_that_opens_as_another_vault_is_closed_again() {
    for signed in [false, true] {
        let mut run = vault_1_known_and_locked(signed);
        // The first file Vault 2's row offers is test.kdbx, Vault 1's.
        let use_file = is_own(|b| matches!(b, B::UseFile(1, _)));
        run.scroll_where(&use_file);
        run.touch_where(&use_file);
        run.rest();
        run.typed("test vault");
        press(&mut run, B::Unlock(1));
        let vault_2 = fill(EN.backup_flow_vault_n, &["2"]);
        let not_it = fill(EN.backup_flow_not_this_vault, &["test.kdbx", &vault_2]);
        // Under Vault 2's presses, further down than the small panel shows.
        let lines = run.page_lines();
        assert!(
            lines.iter().any(|l| l.contains(&not_it)),
            "signed {signed}: {lines:?}"
        );
        // An open vault is taken at once, whatever is typed.
        press(&mut run, B::Open(0));
        run.typed("not its passphrase");
        press(&mut run, B::Unlock(0));
        assert!(
            drawn(&run, EN.vault_error_wrong),
            "signed {signed}: {:?}",
            run.texts()
        );
    }
}
