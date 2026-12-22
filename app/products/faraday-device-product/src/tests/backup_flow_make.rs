//! The backup flow's Make card walked by presses (BACKUP-FLOW §4.4, §4.8, §15.8): a GPG key's
//! name or email asked first, the time asked next, the key made and written into every vault of
//! the plan; and, in the round for a vault added after the key was made, **Copy the key** from
//! the open vault that holds it into the new one, all or none.

#![cfg(test)]

use faraday_backup_flow::{Entry, Press as B, Step};
use faraday_kernel::FileId;
use faraday_port::bytes::Bytes;
use faraday_port::storage::Carry;
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::Run;
use super::backup_flow_way_in::{backup_flow_page, drawn, started_given};
use super::secure_boot_keys::waits_in_the_outbox;
use crate::{AppPress, Press};

pub(super) fn flow(p: FlowPress<Step, B>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::BackupFlow(p),
    )))
}

pub(super) fn own(b: B) -> Press {
    flow(FlowPress::Own(b))
}

pub(super) fn is_own(is: impl Fn(&B) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::BackupFlow(FlowPress::Own(b)),
        ))) if is(b))
    }
}

pub(super) fn press(run: &mut Run, b: B) {
    run.scroll_where(|p| *p == own(b.clone()));
    assert!(
        run.draws_where(|p| *p == own(b.clone())),
        "the press is drawn: {:?}",
        run.texts()
    );
    run.touch(&own(b));
    run.rest();
}

/// A press on the Make card's field `e`: typing goes to it.
pub(super) fn type_in(run: &mut Run, e: Entry, text: &str) {
    run.touch_where(is_own(
        |b| matches!(b, B::Entry(f) | B::EntryAt(f, _) if *f == e),
    ));
    run.rest();
    run.typed(text);
}

/// The flow's Continue.
pub(super) fn forward_press() -> Press {
    flow(FlowPress::continue_hit())
}

pub(super) fn forward(run: &mut Run) {
    run.touch(&forward_press());
    run.rest();
}

/// What a lock left: the kept flow `kept`, with test.kdbx then gpg.kdbx in the outbox.
pub(super) fn two_vault_files(kept: (Text, Bytes)) -> Carry {
    Carry {
        inbox: Vec::new(),
        outbox: vec![
            (
                Text::of("test.kdbx"),
                Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
            ),
            (
                Text::of("gpg.kdbx"),
                Bytes::new(faraday_testkit::gpg_vault().unwrap_or_default()),
            ),
        ],
        kept: vec![kept],
    }
}

/// The kept flow `kept`, with test.kdbx then gpg.kdbx in the outbox and the session's
/// randomness gathered: the next process opens on its Vaults card.
pub(super) fn at_the_vaults_card(kept: (Text, Bytes)) -> Run {
    let run = started_given(two_vault_files(kept), Some([7; 32]));
    assert_eq!(run.page(), backup_flow_page(), "the kept flow opens");
    run
}

/// The vault files vault `v`'s row offers, in the order drawn: test.kdbx, then gpg.kdbx.
fn files_for(run: &mut Run, v: usize) -> Vec<FileId> {
    run.scroll_where(is_own(|b| matches!(b, B::UseFile(w, _) if *w == v)));
    run.runtime
        .hits()
        .iter()
        .filter_map(|h| match &h.press {
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::BackupFlow(FlowPress::Own(B::UseFile(w, file))),
            ))) if *w == v => Some(*file),
            _ => None,
        })
        .collect()
}

/// Vault `v` tried with the outbox's file `nth` (0: test.kdbx, 1: gpg.kdbx) and unlocked.
pub(super) fn unlock(run: &mut Run, v: usize, nth: usize) {
    let files = files_for(run, v);
    assert_eq!(
        files.len(),
        2,
        "both vault files are offered for Vault {}",
        v + 1
    );
    press(run, B::UseFile(v, files[nth]));
    run.typed("test vault");
    press(run, B::Unlock(v));
}

/// "In Vault {n}", as the Make card lists the vaults the key is in.
pub(super) fn in_vault(n: usize) -> String {
    EN.backup_flow_in_vault
        .replace("{}", &EN.backup_flow_vault_n.replace("{}", &n.to_string()))
}

/// Set the time, shown from the Make card: a zone is chosen and the time kept, and the flow is
/// shown again.
pub(super) fn keep_the_time(run: &mut Run) {
    assert_eq!(run.page().0, "settings.SetTime", "Set the time is shown");
    let list = Press::Settings(faraday_settings::Press::ZoneList(true));
    run.scroll_to(&list);
    run.touch(&list);
    run.touch_where(|p| matches!(p, Press::Settings(faraday_settings::Press::Zone(_))));
    run.touch(&Press::Settings(faraday_settings::Press::Keep));
    run.rest();
    assert_eq!(run.page(), backup_flow_page(), "the flow is shown again");
}

/// Invariant: with neither a name nor an email typed, the GPG key's Make is refused: the key stays not made and the flow stays on the Make card.
/// Regression: Make on a GPG key's flow was drawn refused for good, with no name, email or term to make the key from.
/// Owner: app
#[test]
fn make_waits_for_a_name_or_an_email() {
    let mut run = at_the_vaults_card(faraday_backup_flow::test_support::kept_gpg_at_vaults(1));
    unlock(&mut run, 0, 0);
    forward(&mut run);
    assert!(
        run.draws_where(is_own(|b| matches!(
            b,
            B::Entry(Entry::Name) | B::EntryAt(Entry::Name, _)
        ))),
        "the Make card asks for the key's name: {:?}",
        run.texts()
    );
    forward(&mut run);
    assert_eq!(run.page(), backup_flow_page(), "no other page is shown");
    assert!(
        drawn(&run, EN.backup_flow_not_made),
        "nothing is made: {:?}",
        run.texts()
    );
    assert!(
        !drawn(&run, EN.backup_flow_lock_and_write),
        "the flow does not go on to the lock"
    );
}

/// Invariant: a GPG key named on the Make card is not made until the time is checked this power-on: Make shows Set the time, nothing is made by it, and Back finds the name as typed.
/// Regression: The key carried the clock's unchecked reading as its creation date, or the form was emptied by the visit to Set the time (main be45dd563)
/// Owner: app
#[test]
fn make_asks_for_the_time_first() {
    let mut run = at_the_vaults_card(faraday_backup_flow::test_support::kept_gpg_at_vaults(1));
    unlock(&mut run, 0, 0);
    forward(&mut run);
    type_in(&mut run, Entry::Name, "Make Test");
    forward(&mut run);
    assert_eq!(
        run.page().0,
        "settings.SetTime",
        "Set the time is shown: {:?}",
        run.texts()
    );
    run.touch(&Press::Settings(faraday_settings::Press::SetTimeBack));
    run.rest();
    assert_eq!(run.page(), backup_flow_page(), "Back shows the flow again");
    assert!(
        drawn(&run, "Make Test"),
        "the name stands: {:?}",
        run.texts()
    );
    assert!(
        drawn(&run, EN.backup_flow_not_made),
        "nothing was made: {:?}",
        run.texts()
    );
}

/// Invariant: a GPG key made with a name, an email and the time checked goes into every vault of the plan at once: the flow goes on to its Lock card naming the key by its user ID, the Make card lists the key in Vault 1 and in Vault 2, and its public key waits in the Outbox under the key's name.
/// Regression: Make wrote nothing: a GPG key's flow could not get past its Make card; or the public key went to no stick, so nobody could check a signature.
/// Owner: app
#[test]
fn make_writes_the_key_into_every_vault_of_the_plan() {
    let mut run = at_the_vaults_card(faraday_backup_flow::test_support::kept_gpg_at_vaults(2));
    unlock(&mut run, 0, 0);
    unlock(&mut run, 1, 1);
    forward(&mut run);
    type_in(&mut run, Entry::Name, "Make Test");
    type_in(&mut run, Entry::Email, "make@example.org");
    press(&mut run, B::Term(2));
    forward(&mut run);
    keep_the_time(&mut run);
    forward(&mut run);
    assert!(
        drawn(&run, EN.backup_flow_lock_and_write),
        "the flow is at its Lock card: {:?}",
        run.texts()
    );
    assert!(
        drawn(&run, "Make Test <make@example.org>"),
        "the key is named by its user ID: {:?}",
        run.texts()
    );
    run.input(faraday_port::event::Input::Back);
    run.rest();
    // The Make card comes back scrolled to where it was left (its term and Continue), though
    // FLOW-CONTAINER says a step opened starts at its top: the motion store keeps the card's
    // region. Scrolled back up, as a person does, until that is mended.
    run.wheel_until(&|_| false, -40);
    assert!(
        drawn(&run, &in_vault(1)) && drawn(&run, &in_vault(2)),
        "the key is in both vaults: {:?}",
        run.texts()
    );
    waits_in_the_outbox(&mut run, &["make-test-"]);
}

/// Invariant: in the round for a vault added after the key was made, Copy the key copies the key from the open vault that holds it into the new vault, and the flow goes on to its Lock card with the key in both.
/// Regression: The round's Make card was drawn refused for good, so a vault added to a made key's plan could never take the key.
/// Owner: app
#[test]
fn copy_the_key_puts_it_into_the_added_vault() {
    let mut run = at_the_vaults_card(faraday_backup_flow::test_support::kept_gpg_round());
    unlock(&mut run, 0, 1);
    unlock(&mut run, 1, 0);
    forward(&mut run);
    assert!(
        drawn(&run, EN.backup_flow_copy_across) && drawn(&run, EN.backup_flow_copy_key),
        "the round's Make card copies the key: {:?}",
        run.texts()
    );
    forward(&mut run);
    assert!(
        drawn(&run, EN.backup_flow_lock_and_write),
        "the flow is at its Lock card: {:?}",
        run.texts()
    );
    run.input(faraday_port::event::Input::Back);
    run.rest();
    assert!(
        drawn(&run, &in_vault(1)) && drawn(&run, &in_vault(2)),
        "the key is in both vaults: {:?}",
        run.texts()
    );
}

/// Invariant: Copy the key, where the vault the key was made in holds no copy of it, copies nothing: the flow stays on the round's Make card and does not go on to the lock.
/// Regression: A copy from a vault that does not hold the key would leave the new vault empty and still move the flow on as if the key were in it.
/// Owner: app
#[test]
fn copy_the_key_from_a_vault_without_it_copies_nothing() {
    let mut run = at_the_vaults_card(faraday_backup_flow::test_support::kept_gpg_round());
    unlock(&mut run, 0, 0);
    unlock(&mut run, 1, 1);
    forward(&mut run);
    forward(&mut run);
    assert!(
        !drawn(&run, EN.backup_flow_lock_and_write),
        "the flow does not go on to the lock: {:?}",
        run.texts()
    );
    assert!(
        drawn(&run, EN.backup_flow_copy_key),
        "Copy the key is still offered"
    );
}
