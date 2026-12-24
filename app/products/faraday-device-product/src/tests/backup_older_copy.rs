//! An older copy of a vault tried on the backup flow's Vaults card (BACKUP-FLOW §4.2), by presses:
//! **Open this copy?** is asked over the card.
//!
//! The test here can take over a second in a debug build: it starts the whole app twice, and each
//! vault it opens works out its key.

#![cfg(test)]

use faraday_backup_flow::Press as B;
use faraday_backup_flow::test_support::kept_gpg_at_vaults;
use faraday_port::bytes::Bytes;
use faraday_port::event::Input;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault_unlock::Press as U;

use super::backup_flow_make::{is_own, press};
use super::backup_flow_way_in::{backup_flow_page, drawn, kept_by, lock_now, started_given};
use super::vault_older::{asks, listed, sealed_once_more, try_copy, unlock_is};
use super::{Contents, Run, contents};

/// The Vaults card of a plan with one existing vault, after a lock that carried the seal count of
/// that vault; Files holds one copy of it, older than that seal.
fn at_the_card_with_an_older_copy() -> Run {
    let (mut sealed, _) = sealed_once_more();
    // Lock is offered while something is held: the vault as sealed last, unlocked.
    let copies = listed(&sealed);
    try_copy(&mut sealed, &copies[0], "a new passphrase");
    let not_now = contents(|c| matches!(c, Contents::LoadNotNow));
    if sealed.draws_where(&not_now) {
        sealed.touch_where(&not_now);
        sealed.rest();
    }
    lock_now(&mut sealed);
    sealed.rest();
    assert!(sealed.fixtures.kept().is_some(), "{:?}", sealed.texts());
    let mut carry = kept_by(&sealed);
    carry.inbox.clear();
    carry.outbox = vec![(
        Text::of("older.kdbx"),
        Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
    )];
    let (name, flow) = kept_gpg_at_vaults(1);
    carry.kept.retain(|(n, _)| *n != name);
    carry.kept.push((name, flow));
    let run = started_given(carry, Some([7; 32]));
    assert_eq!(run.page(), backup_flow_page(), "{:?}", run.texts());
    run
}

/// Unlock pressed with the older copy's passphrase: the question is up over the card.
fn unlock_asks(run: &mut Run) {
    run.typed("test vault");
    press(run, B::Unlock(0));
    assert!(asks(run), "{:?}", run.texts());
    assert_eq!(run.page(), backup_flow_page(), "over the flow's card");
}

/// Invariant: an older copy unlocked on the Vaults card stops at Open this copy? over the card; Back and Keep locked each leave the vault locked with the row offering Open again, and Open unlocks it for the plan.
/// Regression: the older copy was closed with no question, so its row went back without a word and the copy could not be used.
/// Owner: app
#[test]
fn an_older_copy_on_the_vaults_card_is_asked_about() {
    let mut run = at_the_card_with_an_older_copy();
    let use_file = is_own(|b| matches!(b, B::UseFile(0, _)));
    run.scroll_where(&use_file);
    run.touch_where(&use_file);
    run.rest();
    unlock_asks(&mut run);
    run.input(Input::Back);
    run.rest();
    for way in ["Back", "Keep locked"] {
        assert!(!asks(&run), "{way} puts the question away");
        assert_eq!(run.page(), backup_flow_page(), "{way}");
        assert!(!drawn(&run, EN.backup_flow_unlocked), "{way}: locked");
        press(&mut run, B::Open(0));
        unlock_asks(&mut run);
        let answer = if way == "Back" {
            U::OlderKeep
        } else {
            U::OlderOpen
        };
        run.touch_where(unlock_is(move |u| *u == answer));
        run.rest();
    }
    assert!(!asks(&run));
    assert_eq!(run.page(), backup_flow_page(), "the flow stays on its card");
    assert!(drawn(&run, EN.backup_flow_unlocked), "{:?}", run.texts());
}
