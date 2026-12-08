//! A GPG key restored from its paperkey, by drawn presses alone: Restore from a paperkey under the
//! vault's GPG keys, the public key picked on the sheet, the paperkey typed back and the key kept
//! in the vault.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_port::event::{Input, Key};
use faraday_runtime::{Runtime, Workers};

use super::{Contents, NoWake, Run, contents, gpg, open_the_vault};
use crate::{AppPress, Device, Press};

/// The product with the GPG test vault (one key, not `cert`'s) and `cert` in Files, the vault
/// unlocked on the small panel, its Load sheet declined and its GPG keys shown.
fn at_the_gpg_keys(cert: Vec<u8>) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![(
            faraday_text::Text::of("restored.asc"),
            faraday_port::bytes::Bytes::new(cert),
        )],
        outbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::gpg_vault().unwrap_or_default()),
        )],
        kept: Vec::new(),
    });
    let runtime = Runtime::new(Device, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
        size: (480, 640),
    };
    run.settle();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    open_the_vault(&mut run);
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_drawn(&contents(|c| matches!(c, Contents::LoadNotNow)));
    run.touch_where(contents(|c| matches!(c, Contents::Kind(4))));
    run
}

/// Restore from a paperkey pressed and the one public key of the sheet picked.
fn restore_begun(run: &mut Run) {
    run.touch_where(contents(|c| matches!(c, Contents::RestoreGpg)));
    run.touch(&gpg(faraday_gpg::Press::Pick(0)));
}

/// The records of the vault's GPG keys drawn now, by their place in the vault.
fn key_rows(run: &Run) -> Vec<usize> {
    run.runtime
        .hits()
        .iter()
        .filter_map(|h| match h.press {
            Press::Vaults(faraday_vaults::Press::Contents(Contents::Item(i))) => Some(i),
            _ => None,
        })
        .collect()
}

/// Whether the vault's GPG keys list a key other than those in `before`, scrolled to as a person
/// scrolls the list.
fn another_key(run: &mut Run, before: &[usize]) -> bool {
    let is = |p: &Press| match p {
        Press::Vaults(faraday_vaults::Press::Contents(Contents::Item(i))) => !before.contains(i),
        _ => false,
    };
    run.scroll_where(is);
    run.draws_where(is)
}

/// Invariant: A GPG key's public key in Files, picked on the sheet that Restore from a paperkey under the vault's GPG keys opens, and its paperkey typed back line by line, is kept in the open vault by Restore the key: its row is listed under the vault's GPG keys after Back, and no line or Restore is left to press.
/// Regression: Nothing kept a restored key (the vault composite dropped it) while the page wiped the lines it was made from, or the sheet's list and its press were missing so no restore could begin.
/// Owner: app
#[test]
fn a_paperkey_typed_back_keeps_its_key_in_the_vault() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = at_the_gpg_keys(cert);
    let before = key_rows(&run);
    assert!(!before.is_empty(), "the test vault holds another GPG key");
    assert!(!another_key(&mut run, &before));
    restore_begun(&mut run);
    for line in paperkey.lines() {
        run.typed(line);
        run.input(Input::Key(Key::Enter));
    }
    run.touch(&gpg(faraday_gpg::Press::Restore));
    assert!(
        !run.draws_where(|p| *p == gpg(faraday_gpg::Press::Restore)),
        "the key is kept: nothing is left to restore"
    );
    run.input(Input::Back);
    assert!(
        another_key(&mut run, &before),
        "the restored key is listed in the vault"
    );
}

/// Invariant: Back while a restore is under way ends it, with every line typed, and shows the vault's GPG keys again; nothing is kept.
/// Regression: The restore page, shown with no key's page under it, took Back to the item's way back and left the vault, or kept the lines typed after it was put away.
/// Owner: app
#[test]
fn back_ends_a_restore_under_way() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = at_the_gpg_keys(cert);
    let before = key_rows(&run);
    restore_begun(&mut run);
    run.typed(paperkey.lines().next().unwrap_or_default());
    assert!(run.draws_where(|p| *p == gpg(faraday_gpg::Press::Next)));
    run.input(Input::Back);
    assert!(!run.draws_where(|p| *p == gpg(faraday_gpg::Press::Next)));
    assert!(run.draws_where(contents(|c| matches!(c, Contents::RestoreGpg))));
    assert!(!another_key(&mut run, &before));
}
