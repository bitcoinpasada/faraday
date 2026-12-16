//! A GPG key made new from a vault's contents: the press begins the backup flow, which decides
//! first where the key is kept (docs/BACKUP-FLOW.md).

use faraday_backup_flow::Entry;
use faraday_port::event::Input;
use faraday_strings::EN;

use super::backup_flow_make::{at_the_vaults_card, forward, keep_the_time, type_in, unlock};
use super::backup_flow_way_in::{backup_flow_page, drawn};
use super::gpg_restore::at_the_gpg_keys;
use super::secure_boot_keys::to_vaults;
use super::{Contents, contents, gpg, open_the_vault};

/// Invariant: Make a GPG key under a vault's GPG keys opens the backup flow of a GPG key, and Back from the flow shows that vault's GPG keys again.
/// Regression: no press made a GPG key from the vault's contents: the kind offered only Restore from a paperkey. Then Back left the person on the list of vaults.
/// Owner: app
#[test]
fn make_a_gpg_key_in_the_vault_opens_the_backup_flow() {
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = at_the_gpg_keys(cert);
    run.watch_text();
    run.touch_where(contents(|c| matches!(c, Contents::Add)));
    run.rest();
    assert_eq!(run.page(), backup_flow_page(), "the flow is shown");
    assert!(
        run.texts()
            .iter()
            .any(|t| t.contains(EN.backup_flow_kind_gpg)),
        "it is a GPG key's: {:?}",
        run.texts()
    );
    run.input(Input::Back);
    run.rest();
    assert!(
        run.draws_where(contents(|c| matches!(c, Contents::Add))),
        "Back shows that vault's GPG keys: {:?}",
        run.texts()
    );
}

/// Invariant: a GPG key its backup flow made, shown on its page in the vault before any stick is written, says Not written, and has Back up first in place of Renew; its public key can be exported, and the person is told it waits, and shown as a code on the code sheet; and with another GPG key's flow begun since, Back up first shows the flow that made this key, on its Lock card, and Back from there shows the key's page again.
/// Regression: the page knew nothing of the flow's backup: a key with no copy yet could be renewed and sign, and nothing led back to its backup. Then Back up first opened whichever GPG flow came first.
/// Owner: app
#[test]
fn a_key_whose_backup_waits_has_back_up_first_on_its_page() {
    let mut run = at_the_vaults_card(faraday_backup_flow::test_support::kept_gpg_at_vaults(1));
    run.watch_text();
    unlock(&mut run, 0, 0);
    forward(&mut run);
    type_in(&mut run, Entry::Name, "Make Test");
    forward(&mut run);
    keep_the_time(&mut run);
    forward(&mut run);
    the_gpg_keys(&mut run);
    run.touch_where(contents(|c| matches!(c, Contents::Add)));
    run.rest();
    assert_eq!(run.page(), backup_flow_page(), "another key's flow");
    assert!(!drawn(&run, EN.backup_flow_lock_and_write));
    the_gpg_keys(&mut run);
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    let first = gpg(faraday_gpg::Press::Backup);
    run.scroll_to(&gpg(faraday_gpg::Press::ExportPublic));
    assert!(
        drawn(&run, EN.backup_flow_row_none),
        "the backup is not written: {:?}",
        run.texts()
    );
    assert!(!run.draws_where(|p| *p == gpg(faraday_gpg::Press::Renew)));
    run.touch(&gpg(faraday_gpg::Press::ExportPublic));
    run.rest();
    assert!(
        run.texts()
            .iter()
            .any(|t| t.contains("make-test-") && t.contains("wait")),
        "the public key waits: {:?}",
        run.texts()
    );
    run.touch(&gpg(faraday_gpg::Press::PublicCode));
    run.rest();
    assert!(
        drawn(&run, EN.gpg_gpg_public_key),
        "the code sheet shows it: {:?}",
        run.texts()
    );
    run.input(Input::Back);
    run.rest();
    run.scroll_to(&first);
    run.touch(&first);
    run.rest();
    assert_eq!(run.page(), backup_flow_page(), "the flow is shown again");
    assert!(
        drawn(&run, EN.backup_flow_lock_and_write),
        "it is the flow that made the key: {:?}",
        run.texts()
    );
    // Back looks at each earlier card of the flow, then leaves it.
    for _ in 0..7 {
        if run.page() == backup_flow_page() {
            run.input(Input::Back);
            run.rest();
        }
    }
    assert!(
        run.draws_where(|p| matches!(p, super::Press::Vaults(faraday_vaults::Press::Gpg(_)))),
        "Back shows the key's page again: {:?}",
        run.texts()
    );
}

/// The open vault's GPG keys, from anywhere.
fn the_gpg_keys(run: &mut super::Run) {
    to_vaults(run);
    // A vault left for a key's flow is still the page Vaults shows.
    if !run.draws_where(contents(|c| matches!(c, Contents::Kind(_)))) {
        open_the_vault(run);
        run.rest();
    }
    let keys = contents(|c| matches!(c, Contents::Kind(4)));
    run.scroll_where(&keys);
    run.touch_where(&keys);
    run.rest();
}
