//! A key made here and what a vault's copy of it says at the next start, on a computer that keeps
//! nothing of the session before: saved with no backup it waits still, and in the vault a finished
//! backup sealed it signs (`docs/BACKUP-FLOW.md` §10.2, `main`'s `backup_hold_vault_passphrase`).
//!
//! A test here can take over a second in a debug build: it seals and opens vaults, press by press.

#![cfg(test)]

use std::path::Path;

use faraday_backup::board::Ready;
use faraday_port::bytes::Bytes;
use faraday_port::storage::Carry;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault_contents::Press as Contents;

use super::backup_flow_made::cancel_offered;
use super::backup_flow_way_in::{backup_flow_page, drawn, kept_by, lock_now};
use super::backup_lock_write::{forward, save_into_from, write_to_sticks_from};
use super::backup_release::{backed_up_on_paper, key_back_at, locked_with, started_over, stick};
use super::backup_vault_save::{planned, vault_unlocked};
use super::new_key_shares::not_backed_up;
use super::vaults_marks::to_vaults;
use super::{
    PublishedPress, Run, all_loaded, caution_up, contents, key_typed_on, making_a_wallet_on,
    published, with_vaults_given,
};

const SIZE: (u16, u16, u16) = (1366, 768, 96);

/// A key made here and typed back after a lock, waiting for its backup, with the test vault
/// unlocked beside it; and its words.
fn held_beside_a_vault() -> (Run, String) {
    held_beside(|_| faraday_testkit::test_vault())
}

/// [`held_beside_a_vault`], the vault being the one `of` makes for the key's words.
fn held_beside(of: impl Fn(&str) -> Result<Vec<u8>, faraday_testkit::KitError>) -> (Run, String) {
    let (words, mut carry) = locked_with(|_| Vec::new());
    let vault = of(&words).unwrap_or_default();
    carry
        .outbox
        .push((Text::of("test.kdbx"), Bytes::new(vault)));
    let mut run = key_back_at(SIZE, Path::new(""), &words, carry);
    assert!(not_backed_up(&mut run), "held again: {:?}", run.texts());
    (vault_unlocked(run), words)
}

/// The one vault file a lock left.
fn vault_of(carry: &Carry) -> Vec<u8> {
    let vaults: Vec<&Bytes> = carry
        .outbox
        .iter()
        .filter(|(name, _)| name.as_str().ends_with(".kdbx"))
        .map(|(_, bytes)| bytes)
        .collect();
    assert_eq!(vaults.len(), 1, "one vault file");
    vaults[0].expose().clone()
}

/// Whether a key waits for its backup once `vault` is unlocked and all of it loaded on a computer
/// that knows nothing of it. The vault's own key is a published sample: its caution's Remove takes
/// it away, and the key made here is the one left.
fn waits_after_a_fresh_start(vault: Vec<u8>) -> bool {
    let mut run = with_vaults_given(vec![("test.kdbx", vault)], SIZE, Some([7; 32]));
    to_vaults(&mut run);
    let mut run = all_loaded(run);
    if caution_up(&run) {
        run.touch_where(published(PublishedPress::Remove));
        run.rest();
    }
    run.watch_text();
    not_backed_up(&mut run)
}

/// Invariant: A key made here and saved in a vault with no backup done waits for it still when the vault is unlocked after a restart that kept nothing.
/// Regression: The vault's mark was read by nothing, so a power cycle was a way past the backup (main 1f9ca48db).
/// Owner: app
#[test]
fn a_key_saved_in_a_vault_without_a_backup_waits_after_a_restart() {
    // Unlocked, the vault's contents are the page.
    let (mut run, _) = held_beside_a_vault();
    for press in [
        (|c: &Contents| matches!(c, Contents::Add)) as fn(&Contents) -> bool,
        |c| matches!(c, Contents::SaveKey(_, _, false)),
    ] {
        run.scroll_where(contents(press));
        run.touch_where(contents(press));
        run.rest();
    }
    lock_now(&mut run);
    assert!(waits_after_a_fresh_start(vault_of(&kept_by(&run))));
}

/// Invariant: A vault that was locked while its key's backup was written says the backup is done once it is unlocked and locked again: after a restart that kept nothing, its key waits for nothing.
/// Regression: The mark was taken off the vaults open as the copy was written alone, so a vault locked then held its key for good (main 1f9ca48db).
/// Owner: app
#[test]
fn a_vault_locked_while_its_key_was_backed_up_gives_back_a_key_that_signs() {
    // The vault holds the key's words already, with no mark: the lock makes it.
    let (mut run, words) = held_beside(faraday_testkit::key_vault);
    lock_now(&mut run);
    let carry = kept_by(&run);
    assert!(waits_after_a_fresh_start(vault_of(&carry)));
    let mut run = key_back_at(SIZE, Path::new(""), &words, carry);
    assert!(not_backed_up(&mut run), "{:?}", run.texts());
    let mut run = backed_up_on_paper(run, &words);
    assert!(!not_backed_up(&mut run), "{:?}", run.texts());
    let mut run = vault_unlocked(run);
    lock_now(&mut run);
    assert!(!waits_after_a_fresh_start(vault_of(&kept_by(&run))));
}

/// Invariant: A key typed back once every stick of its backup is written, with none of its keys here, waits for nothing; until then the backup offers no Cancel.
/// Regression: The last stick released only a key in the session then, so the key signed nothing though its backup was finished; or Cancel took away the backup that was to release it.
/// Owner: app
#[test]
fn a_key_typed_back_after_the_last_stick_waits_for_nothing() {
    let (run, words) = held_beside_a_vault();
    let run = planned(making_a_wallet_on(run));
    let mut run = write_to_sticks_from(save_into_from(run, &words, Ready::PaperAndVault));
    forward(&mut run);
    let kit = super::Kit::with_an_empty_stick();
    let mut run = started_over((480, 640, 286), &kit.0, kept_by(&run));
    assert_eq!(run.page(), backup_flow_page(), "{:?}", run.texts());
    assert!(!cancel_offered(&mut run), "{:?}", run.texts());
    stick(&mut run, true);
    super::backup_flow_make::forward(&mut run);
    for _ in 0..20 {
        run.settle();
        run.rest();
    }
    stick(&mut run, false);
    super::backup_flow_make::forward(&mut run);
    assert!(drawn(&run, EN.backup_flow_done_button), "{:?}", run.texts());
    let mut run = key_typed_on(run, &words);
    assert!(!not_backed_up(&mut run), "{:?}", run.texts());
}

/// Invariant: The vault that Back up's Lock and write sealed says the backup is done: unlocked after a restart that kept nothing, its key waits for nothing.
/// Regression: The key was held while its own backup's vaults were sealed, so each said the backup was pending and a restored key never signed (main 1f9ca48db).
/// Owner: app
#[test]
fn the_vault_a_backup_sealed_gives_back_a_key_that_signs() {
    let (run, words) = held_beside_a_vault();
    let run = planned(making_a_wallet_on(run));
    let mut run = write_to_sticks_from(save_into_from(run, &words, Ready::PaperAndVault));
    forward(&mut run);
    let carry = kept_by(&run);
    assert!(!waits_after_a_fresh_start(vault_of(&carry)));

    // Its sticks are not written: in the session that made it the key waits on.
    let mut next = key_back_at(SIZE, Path::new(""), &words, carry);
    assert!(not_backed_up(&mut next), "{:?}", next.texts());
}
