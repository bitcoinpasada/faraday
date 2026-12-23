//! Change passphrase on a vault an item was moved out of, run whole (`docs/VAULT.md` §7.2,
//! `main`'s `vault_lock_one`): the vault the item went to is locked first.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

#![cfg(test)]

use faraday_strings::EN;

use super::vault_rekey::{changed, contents_page, unlock};
use super::{Contents, Run, contents, with_vaults_given};
use crate::{AppPress, Press};

/// The vault list's rows, as drawn.
fn listed(run: &Run) -> Vec<Press> {
    let mut rows: Vec<Press> = Vec::new();
    for hit in run.runtime.hits() {
        if matches!(
            hit.press,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        ) && !rows.contains(&hit.press)
        {
            rows.push(hit.press.clone());
        }
    }
    rows
}

/// The test vault and the GPG vault in the Outbox, each unlocked from its row of the vault list
/// with its Load sheet declined: the second one's contents are shown.
fn two_open() -> Run {
    let mut run = with_vaults_given(
        vec![
            (
                "test.kdbx",
                faraday_testkit::test_vault().unwrap_or_default(),
            ),
            ("gpg.kdbx", faraday_testkit::gpg_vault().unwrap_or_default()),
        ],
        (480, 640, 286),
        None,
    );
    let bar = Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    )));
    let tile = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    )));
    for n in 0..2 {
        // A wide window's sidebar; else the small panel's Home tile; from a vault's contents,
        // Back lands on the list.
        if n > 0 {
            run.input(faraday_port::event::Input::Back);
        } else if super::has(&run, &bar) {
            run.touch(&bar);
        } else {
            run.touch(&tile);
        }
        run.rest();
        let rows = listed(&run);
        assert_eq!(rows.len(), 2, "both vaults are listed");
        run.touch(&rows[n]);
        run.rest();
        run.typed("test vault");
        run.touch_where(unlock());
        run.rest();
        let not_now = contents(|c| matches!(c, Contents::LoadNotNow));
        if run.draws_where(&not_now) {
            run.touch_where(not_now);
            run.rest();
        }
    }
    assert_eq!(run.page(), contents_page(), "the second vault's contents");
    run
}

/// Invariant: With two vaults open and an item of one moved into the other, a new passphrase saved on the vault it left is not sealed: a note names the vault to lock first, and the vault stays open.
/// Regression: the original was sealed at once without the item while the target's file did not hold it, so a power-off lost the item moved.
/// Owner: app
#[test]
fn change_passphrase_names_the_vault_a_moved_item_went_to() {
    let mut run = two_open();
    // The test vault's tab (the tabs follow the files' order), its Bitcoin keys and its key.
    let test_vault = contents(|c| *c == Contents::Tab(0));
    run.touch_where(&test_vault);
    run.rest();
    run.touch_where(contents(|c| *c == Contents::Kind(0)));
    run.rest();
    run.bring_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    for press in [Contents::MoveTo, Contents::CopyPick(0), Contents::CopyGo] {
        run.touch_where(contents(move |c| *c == press));
        run.rest();
    }
    // Back on the vault the key left.
    run.touch_where(&test_vault);
    run.rest();
    run.watch_text();
    changed(&mut run, false);
    // The words after the vault's name, short enough to stand on one line of the note.
    let tail = EN
        .vault_moved_lock_first
        .split("{}")
        .nth(1)
        .unwrap_or_default();
    let tail = tail.trim().get(..18).unwrap_or_default();
    assert!(run.shows_text(tail), "{:?}", run.texts());
    assert_eq!(run.page(), contents_page(), "the vault stays open");
}
