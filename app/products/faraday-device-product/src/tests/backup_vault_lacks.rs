//! A backup's vault that no longer holds what the plan puts in it, or was locked by itself, by the
//! presses a person makes (`docs/BACKUP-FLOW.md` §10.2, §15.8): the backup never says the vault is
//! done, never writes it to a stick, and has a way on.

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Ready};
use faraday_fixture_adapters::Scripted;
use faraday_plan::Item;
use faraday_port::event::Input;
use faraday_port::storage::StickId;
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_way_in::{kept_by, lock_now, started_given};
use super::backup_lock_write::{at_save_into, at_write_to_sticks, at_write_to_sticks_with, open};
use super::backup_seed_files::{the_card_past_the_flow, to_the_board};
use super::backup_sticks_read_back::{a_stick_put_in, vault_files};
use super::backup_vault_save::vault_unlocked;
use super::vault_rekey::{changed, lead, unlock};
use super::{
    AppPress, Contents, ORDINARY, Run, back_up, back_up_continue, contents, go_to, open_the_vault,
};
use crate::Press;

/// The open vault's page, from the vault list.
fn the_vault(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    if !run.draws_where(contents(|c| matches!(c, Contents::Kind(0)))) {
        open_the_vault(run);
        run.rest();
    }
}

/// The vault still locked, of the two listed, unlocked: the one with no Lock on its card.
pub(super) fn second_unlocked(run: &mut Run) {
    use faraday_vault_list::Press as List;
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    let listed = |run: &Run| -> Vec<List> {
        let hits = run.runtime.hits().iter();
        hits.filter_map(|h| match &h.press {
            Press::Vaults(faraday_vaults::Press::List(l)) => Some(l.clone()),
            _ => None,
        })
        .collect()
    };
    let all = listed(run);
    let open = |f: &List| {
        all.iter()
            .any(|o| matches!((o, f), (List::Lock(g), List::Open(f)) if g == f))
    };
    let locked = all
        .iter()
        .find(|l| matches!(l, List::Open(_)) && !open(l))
        .expect("the locked vault is listed");
    run.touch(&Press::Vaults(faraday_vaults::Press::List(locked.clone())));
    run.typed("test vault");
    run.touch_where(unlock());
    run.rest();
}

/// The process after the lock `run` made, its vault unlocked again.
fn unlocked_after(run: &Run) -> Run {
    vault_unlocked(started_given(kept_by(run), Some([7; 32])))
}

/// Write to sticks reached with the plan's seed the one seed in its vault.
pub(super) fn at_write_with_one_seed() -> Run {
    at_write_to_sticks_with(faraday_testkit::empty_vault("Home", 0x31).unwrap_or_default())
}

/// The seed of the open vault on screen deleted.
fn seed_deleted(run: &mut Run) {
    run.touch_where(contents(|c| matches!(c, Contents::Kind(0))));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    let delete = Press::Vaults(faraday_vaults::Press::Contents(Contents::HoldDelete));
    run.hold(&delete);
    run.rest();
}

/// Wallets, where Back up was left on Write to sticks.
pub(super) fn back_at_back_up(run: &mut Run) {
    go_to(
        run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
        faraday_home::Place::Wallets,
    );
    run.rest();
}

fn own(p: BackUp) -> Press {
    back_up(FlowPress::Own(p))
}

fn forward(run: &mut Run) {
    let forward = back_up_continue();
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
}

/// Back up's Continue pressed, and whether it is refused with `why`, which goes by itself.
pub(super) fn refused_with(run: &mut Run, why: &'static str) -> bool {
    let forward = back_up_continue();
    run.scroll_to(&forward);
    run.touch(&forward);
    let mut lines = run.texts().join(" ");
    run.rest();
    let at = run.over_the_page(240, 320);
    for dy in [40, -40] {
        for _ in 0..48 {
            run.input(Input::Wheel { at, dx: 0, dy });
            run.rest();
            lines.push_str(&run.texts().join(" "));
        }
    }
    assert!(lines.contains(lead(why)), "{lines}");
    true
}

/// Invariant: Lock and write is refused, saying why, once a key the plan puts in the vault was deleted from it, and nothing is locked.
/// Regression: The vault's item stayed done by its mark, so the vault was sealed without the key, its stick listed as written, and the held key released with no backup.
/// Owner: app
#[test]
fn a_key_deleted_from_the_vault_stops_lock_and_write() {
    let mut run = at_write_with_one_seed();
    the_vault(&mut run);
    seed_deleted(&mut run);
    back_at_back_up(&mut run);
    let lock = own(BackUp::Open(Item::Sticks));
    assert!(!super::has(&run, &lock), "Write to sticks waits again");
    open(&mut run, Item::Vault(0));
    // Save into again, and on to Write to sticks.
    for _ in 0..4 {
        if run.shows_text(EN.backup_flow_lock_and_write) {
            break;
        }
        forward(&mut run);
    }
    forward(&mut run);
    assert!(run.fixtures.kept().is_some(), "locked: {:?}", run.texts());
    let (_kit, next) = a_stick_put_in(&run);
    let sticks = vault_files(&next);
    assert_eq!(sticks.len(), 1, "{:?}", next.texts());
    let seed = format!("words {ORDINARY}");
    assert!(sticks[0].contains(&seed), "{:?}", sticks[0]);
}

/// Invariant: A vault locked after Lock and write without a key the plan puts in it is not written to its stick, and the Write card says so.
/// Regression: The vault's file was taken by its name alone, so the stick was written without the key and counted as the backup.
/// Owner: app
#[test]
fn a_key_deleted_after_the_lock_keeps_the_vault_off_the_stick() {
    let mut run = at_write_with_one_seed();
    forward(&mut run);
    let mut run = unlocked_after(&run);
    seed_deleted(&mut run);
    lock_now(&mut run);
    let (_kit, next) = a_stick_put_in(&run);
    assert_eq!(vault_files(&next), Vec::<Vec<String>>::new());
    assert!(
        next.shows_text("was locked without this: Seed"),
        "{:?}",
        next.texts()
    );
}

/// Invariant: A vault sealed by itself after Save into and unlocked again is sealed at Lock and write, and its stick can be written.
/// Regression: The vault had no change since it was opened, so the lock wrote no file of it, and every stick put in was refused.
/// Owner: app
#[test]
fn a_vault_sealed_by_itself_before_lock_and_write_is_written() {
    let mut run = at_write_to_sticks();
    the_vault(&mut run);
    changed(&mut run, false);
    run.typed("a new passphrase");
    run.touch_where(unlock());
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
        run.rest();
    }
    back_at_back_up(&mut run);
    forward(&mut run);
    let (_kit, next) = a_stick_put_in(&run);
    let written = next.fixtures.written();
    let vaults = written
        .iter()
        .filter(|(_, name, _)| name.as_str().ends_with(".kdbx"));
    assert_eq!(vaults.count(), 1, "{:?}", next.texts());
}

/// Invariant: With one vault open, Save into for the plan's second vault is refused, saying which it is already; with another vault unlocked it is taken, and Lock and write goes on.
/// Regression: Both items read done with one vault file, and Lock and write then asked to unlock a vault that was open, with no way on.
/// Owner: app
#[test]
fn one_open_vault_is_not_taken_for_two_of_the_plans() {
    let first = faraday_testkit::test_vault().unwrap_or_default();
    let second = faraday_testkit::empty_vault("Second", 0x42).unwrap_or_default();
    let vaults = vec![("test.kdbx", first), ("second.kdbx", second)];
    let mut run = at_save_into(vaults, Ready::TwoVaults);
    // Save into the first; Next, on to the second.
    forward(&mut run);
    forward(&mut run);
    assert!(
        !run.shows_text(lead(EN.backup_vault_taken)),
        "nothing is refused before a press"
    );
    assert!(refused_with(&mut run, EN.backup_vault_taken));
    second_unlocked(&mut run);
    back_at_back_up(&mut run);
    // Save into; on to the envelopes; the envelopes ready.
    for _ in 0..3 {
        forward(&mut run);
    }
    open(&mut run, Item::Sticks);
    forward(&mut run);
    assert!(run.fixtures.kept().is_some(), "locked: {:?}", run.texts());
}

/// The vault files `run`'s lock kept, by name.
fn vaults_kept(run: &Run) -> Vec<(Text, Vec<u8>)> {
    let kept = kept_by(run);
    let all = kept.inbox.iter().chain(&kept.outbox);
    all.filter(|(name, _)| name.as_str().ends_with(".kdbx"))
        .map(|(name, bytes)| (name.clone(), bytes.expose().clone()))
        .collect()
}

/// Invariant: Back up begun again on a wallet whose sticks are written but whose backup is not Done makes no checklist of a plan changed on its board, and says the backup is past its lock: nothing is locked, and the open vault keeps the plan it was written with.
/// Regression: The checklist was made and its plan saved into the open vault, and its Lock and write kept every stick as written, with the vault as it was before.
/// Owner: app
#[test]
fn a_written_backup_not_done_takes_no_new_plan_and_no_new_lock() {
    let mut run = at_write_with_one_seed();
    forward(&mut run);
    let (_kit, mut next) = a_stick_put_in(&run);
    assert_eq!(vault_files(&next).len(), 1, "{:?}", next.texts());
    next.fixtures
        .input(&[Scripted::Stick(StickId(Text::of("stick")), false)]);
    next.settle();
    next.rest();
    the_card_past_the_flow(&mut next);
    to_the_board(&mut next);
    // Behind Add, the vault is to keep the plan no longer. A plan customised before the lock is read
    // back so.
    let board = |p| own(BackUp::Board(Box::new(p)));
    next.scroll_to(&board(BoardPress::Customize));
    if super::has(&next, &board(BoardPress::Customize)) {
        next.touch(&board(BoardPress::Customize));
        next.rest();
    }
    for (name, press) in [
        ("Add", BoardPress::OpenList),
        ("the vault keeps the plan", BoardPress::VaultKeeps(0)),
        ("the list's way out", BoardPress::CloseList),
    ] {
        let press = board(press);
        next.scroll_to(&press);
        assert!(super::has(&next, &press), "{name}: {:?}", next.texts());
        next.touch(&press);
        next.rest();
    }
    assert!(refused_with(&mut next, EN.backup_flow_past_lock));
    assert!(next.fixtures.kept().is_none(), "not locked");
    lock_now(&mut next);
    let same = vaults_kept(&next) == vaults_kept(&run);
    assert!(same, "the vault is as the backup's lock sealed it");
}
