//! A plan changed after the lock, by the presses a person makes (`docs/BACKUP-FLOW.md` §15.8): from
//! Back up's board to the wallet's backup flow, whose round fills the vault again, locks it and
//! writes its stick again.

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Thing, Zone};
use faraday_fixture_adapters::Scripted;
use faraday_port::event::Input;
use faraday_port::storage::StickId;
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_make::{forward as flow_forward, forward_press};
use super::backup_flow_way_in::{backup_flow_page, kept_by};
use super::backup_seed_files::{the_card_from_the_flow, the_card_past_the_flow, to_the_board};
use super::backup_sticks_read_back::{
    PASS, a_stick_put_in, locked_with_the_passphrase_alone, put_in_after_another, vault_files,
    with_sticks_out,
};
use super::backup_vault_lacks::{at_write_with_one_seed, second_unlocked};
use super::{Contents, ORDINARY, Run, back_up, back_up_continue, contents};
use crate::Press;

/// Press `p` of Back up's board, where it is drawn once brought into view.
fn board(run: &mut Run, p: BoardPress) -> bool {
    let press = back_up(FlowPress::Own(BackUp::Board(Box::new(p))));
    run.scroll_to(&press);
    let drawn = super::has(run, &press);
    if drawn {
        run.touch(&press);
        run.rest();
    }
    drawn
}

/// The wallet's backup flow, from its row on Home.
fn on_the_flow(run: &mut Run) {
    let resume = |p: &Press| {
        let going = faraday_kernel::session::Going::Create;
        super::session_press(p) == Some(&faraday_present::SessionPress::Resume(going))
    };
    for _ in 0..8 {
        if !run.draws_where(resume) {
            run.input(Input::Back);
            run.rest();
        }
    }
    assert!(run.draws_where(resume), "{:?}", run.texts());
    run.touch_where(resume);
    run.rest();
    assert_eq!(run.page(), backup_flow_page(), "{:?}", run.texts());
}

/// From the flow with its vault open, on to the round's copy, then through Lock and write.
fn copied_and_locked(next: &mut Run) {
    for line in [EN.backup_flow_copy_key, EN.backup_flow_lock_and_write] {
        // The Vaults card's Continue stands before the copy's.
        for _ in 0..3 {
            if !next.shows_text(line) {
                next.scroll_to(&forward_press());
                flow_forward(next);
            }
        }
        assert!(next.shows_text(line), "{line}: {:?}", next.texts());
    }
    flow_forward(next);
    assert!(next.fixtures.kept().is_some(), "locked: {:?}", next.texts());
}

/// Invariant: With every stick written and the vault unlocked again, the wallet's description taken out of a vault on Back up's board sends the backup back to that vault: Copy the key fills it as the plan now is, Lock and write locks it, and its stick is written again with the seed and without the description.
/// Regression: A change made on Back up's board past the lock went nowhere, and the round had no way to its lock.
/// Owner: app
#[test]
fn a_vault_changed_past_the_lock_is_filled_locked_and_written_again() {
    let mut run = at_write_with_one_seed();
    let forward = back_up_continue();
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    let (_kit, mut next) = a_stick_put_in(&run);
    let was = vault_files(&next).remove(0);
    let description = |lines: &[String]| lines.iter().any(|l| l.starts_with("wallet "));
    assert!(description(&was), "{was:?}");
    // The second lock seals the vault again, which draws on the session's randomness.
    next.fixtures.randomness([7; 32]);
    let stick = StickId(Text::of("stick"));
    next.fixtures.input(&[Scripted::Stick(stick, false)]);
    next.settle();
    next.rest();
    the_card_past_the_flow(&mut next);
    to_the_board(&mut next);
    board(&mut next, BoardPress::Customize);
    let off = BoardPress::Off(Zone::Vault(0, 0, 0), Thing::Whole);
    assert!(board(&mut next, off), "{:?}", next.texts());
    on_the_flow(&mut next);
    copied_and_locked(&mut next);
    let (_kit, last) = a_stick_put_in(&next);
    let files = vault_files(&last);
    assert_eq!(files.len(), 1, "{:?}", last.texts());
    assert!(!description(&files[0]), "{:?}", files[0]);
    let seed = format!("words {ORDINARY}");
    assert!(files[0].contains(&seed), "{:?}", files[0]);
}

/// Invariant: A key the person moved from a vault of their own into a vault of the backup past its Lock and write is theirs: after a change of the plan, Copy the key fills that vault again and the key is still in the file the next lock writes, beside what the plan keeps there.
/// Regression: The backup took a key of the wallet's that it found in its vault for its own and took it out again, so with the key loaded and in no other vault the one digital copy went at the lock.
/// Owner: app
#[test]
fn a_key_moved_into_a_vault_of_the_backup_past_the_lock_stays() {
    let run = locked_with_the_passphrase_alone();
    let mut carry = kept_by(&run);
    let own = faraday_testkit::key_vault(ORDINARY).expect("a vault");
    carry
        .inbox
        .push((Text::of("own.kdbx"), faraday_port::bytes::Bytes::new(own)));
    let (_kit, mut next) = with_sticks_out(carry, &["stick"]);
    put_in_after_another(&mut next, &["stick"]);
    let was = vault_files(&next).remove(0);
    let pass = format!("passphrase {PASS}");
    assert!(was.contains(&pass), "{was:?}");
    assert!(!was.iter().any(|l| l.contains(ORDINARY)), "{was:?}");
    next.fixtures.randomness([7; 32]);
    let stick = StickId(Text::of("stick"));
    next.fixtures.input(&[Scripted::Stick(stick, false)]);
    next.settle();
    next.rest();

    // Both vaults unlocked, the wallet and the person's own key loaded.
    for _ in 0..2 {
        second_unlocked(&mut next);
        let load = contents(|c| matches!(c, Contents::LoadTicked));
        if next.draws_where(&load) {
            next.touch_where(&load);
            next.rest();
        }
    }
    // The person's vault is the one with a key: its key moved to the other.
    let key = contents(|c| matches!(c, Contents::Item(_)));
    for tab in 0..2 {
        next.touch_where(contents(move |c| *c == Contents::Tab(tab)));
        next.rest();
        next.touch_where(contents(|c| *c == Contents::Kind(0)));
        next.rest();
        if next.shows_text("bf459b98") {
            break;
        }
    }
    next.touch_where(key);
    next.rest();
    for press in [Contents::MoveTo, Contents::CopyPick(0), Contents::CopyGo] {
        next.touch_where(contents(move |c| *c == press));
        next.rest();
    }

    the_card_from_the_flow(&mut next);
    to_the_board(&mut next);
    board(&mut next, BoardPress::Customize);
    let off = BoardPress::Off(Zone::Vault(0, 0, 0), Thing::Whole);
    assert!(board(&mut next, off), "{:?}", next.texts());
    on_the_flow(&mut next);
    copied_and_locked(&mut next);
    let (_kit, last) = a_stick_put_in(&next);
    let files = vault_files(&last);
    let file = files.iter().find(|f| f.contains(&pass));
    let file = file.expect("the vault of the backup is written again");
    assert!(!file.iter().any(|l| l.starts_with("wallet ")), "{file:?}");
    assert!(file.contains(&format!("words {ORDINARY}")), "{file:?}");
}
