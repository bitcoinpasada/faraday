//! The backup flow's Vaults card walked by presses (BACKUP-FLOW §4.3): the existing vault of the
//! plan tried with a vault file of the outbox, opened, its passphrase typed and **Unlock {file}**
//! pressed; the vault owner unlocks it, and Continue goes on to Make once it is open.

use faraday_backup_flow::{Press as B, Step};
use faraday_port::bytes::Bytes;
use faraday_port::storage::Carry;
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::Run;
use super::backup_flow_way_in::{backup_flow_page, drawn, started_from};
use crate::{AppPress, Press};

fn flow(p: FlowPress<Step, B>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::BackupFlow(p),
    )))
}

fn is_own(is: impl Fn(&B) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::BackupFlow(FlowPress::Own(b)),
        ))) if is(b))
    }
}

/// The flow kept at its Vaults card, Vault 1 an existing vault, with the test vault in the
/// outbox: the next process opens on the card.
fn at_the_vaults_card() -> Run {
    let (name, body) = faraday_backup_flow::test_support::kept_secure_boot_at_vaults();
    let run = started_from(Carry {
        inbox: Vec::new(),
        outbox: vec![(
            Text::of("test.kdbx"),
            Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        kept: vec![(name, body)],
    });
    assert_eq!(run.page(), backup_flow_page(), "the kept flow opens");
    run
}

fn press(run: &mut Run, is: impl Fn(&B) -> bool) {
    run.touch_where(is_own(is));
    run.rest();
}

fn forward(run: &mut Run) {
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
}

/// Invariant: on the Vaults card Continue is refused until the plan's vault is open; Use test.kdbx for Vault 1 opens its passphrase field, a wrong passphrase leaves it locked with the wrong passphrase said, the right one unlocks it through the vault owner, and Continue then opens the Make card.
/// Regression: The Vaults card's presses reached nothing: no vault could be unlocked from the backup flow, so its Continue waited for good.
/// Owner: app
#[test]
fn the_vaults_card_unlocks_its_vault_and_goes_on_to_make() {
    let mut run = at_the_vaults_card();
    forward(&mut run);
    assert!(
        !drawn(&run, EN.backup_flow_card_make),
        "Continue is refused while the vault is locked"
    );
    press(&mut run, |b| matches!(b, B::UseFile(0, _)));
    run.typed("not the passphrase");
    press(&mut run, |b| matches!(b, B::Unlock(0)));
    assert!(
        drawn(&run, EN.vault_error_wrong),
        "a wrong passphrase is said: {:?}",
        run.texts()
    );
    assert!(
        !drawn(&run, EN.backup_flow_unlocked),
        "the vault stays locked"
    );
    forward(&mut run);
    assert!(
        !drawn(&run, EN.backup_flow_card_make),
        "Continue is still refused"
    );
    run.typed("test vault");
    press(&mut run, |b| matches!(b, B::Unlock(0)));
    assert!(
        drawn(&run, EN.backup_flow_unlocked),
        "the vault is unlocked: {:?}",
        run.texts()
    );
    forward(&mut run);
    assert!(
        drawn(&run, EN.backup_flow_card_make),
        "Continue opens Make: {:?}",
        run.texts()
    );
}

/// Invariant: I do not have its passphrase, under the vault being opened, gives up the file tried for it: the passphrase field closes and the row offers the vault files again; nothing is unlocked.
/// Regression: The file tried for a vault could not be given up, so a vault whose passphrase the person lacks held the Vaults card.
/// Owner: app
#[test]
fn i_do_not_have_its_passphrase_gives_the_file_up() {
    let mut run = at_the_vaults_card();
    press(&mut run, |b| matches!(b, B::UseFile(0, _)));
    assert!(
        run.draws_where(is_own(|b| matches!(b, B::Unlock(0)))),
        "the passphrase field and Unlock are drawn"
    );
    press(&mut run, |b| matches!(b, B::NoPassphrase(0)));
    assert!(
        !run.draws_where(is_own(|b| matches!(b, B::Unlock(0)))),
        "Unlock is gone with the file"
    );
    // The row offers the file again.
    press(&mut run, |b| matches!(b, B::UseFile(0, _)));
    assert!(
        !drawn(&run, EN.backup_flow_unlocked),
        "nothing was unlocked"
    );
}
