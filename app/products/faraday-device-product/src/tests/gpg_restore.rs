//! A GPG key restored from its paperkey, by drawn presses alone: Restore from a paperkey under the
//! vault's GPG keys, the public key picked on the sheet, the paperkey typed back and the key kept
//! in the vault. The sheet is the sheet organism's, over the contents.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_port::event::{Input, Key};
use faraday_runtime::{Runtime, Workers};

use super::{Contents, NoWake, Run, contents, gpg, open_the_vault};
use crate::{AppPress, Device, Press};

/// The product with the GPG test vault (one key, not `cert`'s) and `cert` in Files, the vault
/// unlocked on the small panel, its Load sheet declined and its GPG keys shown.
pub(super) fn at_the_gpg_keys(cert: Vec<u8>) -> Run {
    at_the_gpg_keys_with("restored.asc", cert)
}

/// The same, with the Inbox's one file named `name` and holding `bytes`.
pub(super) fn at_the_gpg_keys_with(name: &str, cert: Vec<u8>) -> Run {
    at_the_gpg_keys_with_files(vec![(name, cert)])
}

/// The same, with the Inbox holding each of `files`, by name and bytes.
pub(super) fn at_the_gpg_keys_with_files(files: Vec<(&str, Vec<u8>)>) -> Run {
    at_the_gpg_keys_on(Path::new(""), files)
}

/// The same, with the sticks of the folder `kit` pulled first.
fn at_the_gpg_keys_on(kit: &Path, files: Vec<(&str, Vec<u8>)>) -> Run {
    let mut fixtures = Fixtures::device(kit);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: files
            .into_iter()
            .map(|(name, bytes)| {
                (
                    faraday_text::Text::of(name),
                    faraday_port::bytes::Bytes::new(bytes),
                )
            })
            .collect(),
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
    if kit.as_os_str().is_empty() {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))));
    } else {
        // The pull brings up Unlock for the vault that waits: Back of it is the list of vaults.
        super::backup_kef_paper::plug(&mut run, false);
        run.input(Input::Back);
        run.rest();
    }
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
    // The keys stand under the vault's head (Rename, Change passphrase, Memory): down to them.
    run.scroll_where(contents(|c| matches!(c, Contents::Item(_))));
    run
}

/// Restore from a paperkey pressed and the one public key of the sheet picked.
fn restore_begun(run: &mut Run) {
    run.touch_where(contents(|c| matches!(c, Contents::RestoreGpg)));
    run.touch(&gpg(faraday_gpg::Press::Pick(0)));
}

/// The records of the vault's GPG keys drawn now, by their place in the vault.
pub(super) fn key_rows(run: &Run) -> Vec<usize> {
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

/// The lines the restore page draws that name the paperkey's line being typed ("Line 1 of 24").
fn line_shown(run: &Run, n: u32) -> bool {
    let at = format!("Line {n} ");
    let alone = format!("Line {n}");
    run.texts()
        .iter()
        .any(|t| t.starts_with(&at) || *t == alone)
}

/// Invariant: Back while a restore is under way ends it and forgets every line typed: the vault's GPG keys and Restore from a paperkey are drawn again, nothing is kept, and the restore begun again asks for line 1.
/// Regression: Back left the restore page up over the contents, or the lines checked before it were kept and a restore begun again went on from them.
/// Owner: app
#[test]
fn back_ends_a_restore_under_way() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = at_the_gpg_keys(cert);
    run.watch_text();
    let before = key_rows(&run);
    restore_begun(&mut run);
    // Line 1 typed whole ends by itself at its last digit.
    run.typed(paperkey.lines().next().unwrap_or_default());
    assert!(line_shown(&run, 2), "line 1 is checked: {:?}", run.texts());
    run.input(Input::Back);
    assert!(
        !line_shown(&run, 2),
        "the lines are gone with the restore: {:?}",
        run.texts()
    );
    assert!(run.draws_where(contents(|c| matches!(c, Contents::RestoreGpg))));
    assert!(!another_key(&mut run, &before));
    restore_begun(&mut run);
    assert!(
        line_shown(&run, 1) && !line_shown(&run, 2),
        "the restore begun again asks for line 1: {:?}",
        run.texts()
    );
}

/// Invariant: Restore from a paperkey opens Restore a GPG key as a sheet over the vault's contents, which stay drawn under it; Cancel, Escape and Back each close it with the contents shown as they were, and a public key's row on it begins the restore of its key.
/// Regression: The sheet was drawn as a page in place of the contents, with a Cancel of its own and no way out by Escape, or a row of it began nothing.
/// Owner: app
#[test]
fn restore_a_gpg_key_is_a_sheet_over_the_contents() {
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = at_the_gpg_keys(cert);
    run.watch_text();
    let page = run.page();
    let restore = contents(|c| matches!(c, Contents::RestoreGpg));
    // The template takes the presses under a sheet away; what the contents draw stays.
    let under = |run: &Run| {
        run.texts()
            .iter()
            .any(|t| t == faraday_strings::EN.gpg_restore_action)
    };
    let ways_out: [&dyn Fn(&mut Run); 3] = [
        &|run| run.touch(&gpg(faraday_gpg::Press::PickCancel)),
        &|run| run.input(Input::Key(Key::Escape)),
        &|run| run.input(Input::Back),
    ];
    for way_out in ways_out {
        run.touch_where(&restore);
        run.after_the_slide();
        assert_eq!(run.sheets(), 1, "Restore a GPG key is a sheet");
        assert_eq!(run.page(), page, "the contents stay the page");
        assert!(
            under(&run),
            "the vault's GPG keys are drawn under the sheet"
        );
        assert!(run.draws_where(|p| *p == gpg(faraday_gpg::Press::Pick(0))));
        way_out(&mut run);
        assert_eq!(run.sheets(), 0, "the sheet is closed");
        assert_eq!(run.page(), page);
        assert!(run.draws_where(&restore));
    }
    restore_begun(&mut run);
    assert_eq!(run.sheets(), 0);
    assert!(line_shown(&run, 1), "the restore asks for line 1");
}

/// Invariant: The paperkey line of a restore is a plain field of the text-field part with the paperkey's own rule on what goes in: hex digits come out in capitals, Left and Delete work at the caret, a press on the line places it, and a letter that is no hex digit is refused and the line kept.
/// Regression: The line was a string the page pushed characters onto and popped from, so a caret key and Delete did nothing and a press on it only focused it.
/// Owner: app
#[test]
fn the_paperkey_line_takes_a_caret_a_delete_and_a_press() {
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = at_the_gpg_keys(cert);
    run.watch_text();
    restore_begun(&mut run);
    run.typed("ab12");
    run.rest();
    assert!(run.texts().iter().any(|t| t == "AB12"), "{:?}", run.texts());
    run.input(Input::Key(Key::Left));
    run.input(Input::Key(Key::Delete));
    run.rest();
    assert!(run.texts().iter().any(|t| t == "AB1"), "{:?}", run.texts());
    let at = super::along(&run, "AB1", 1, 3);
    super::press_at(&mut run, at);
    run.typed("fg");
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == "AFB1"),
        "f goes in at the caret in capitals and g is refused: {:?}",
        run.texts()
    );
}

/// Invariant: A stick put in while a paperkey's line is being typed empties that line and keeps the lines checked: with the stick out again the restore still asks for line 2, and line 2 typed whole is taken.
/// Regression: The line being typed was kept through a stick's visit, a part of a private key held with a stick in.
/// Owner: app
#[test]
fn a_stick_put_in_empties_the_paperkeys_line_and_keeps_the_lines_checked() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let kit = super::Kit::with_an_empty_stick();
    let mut run = at_the_gpg_keys_on(&kit.0, vec![("restored.asc", cert)]);
    run.watch_text();
    restore_begun(&mut run);
    let mut lines = paperkey.lines();
    run.typed(lines.next().expect("line 1"));
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(line_shown(&run, 2), "line 1 is taken: {:?}", run.texts());
    run.typed("ab12");
    run.rest();
    let typed = |run: &Run| run.texts().iter().any(|t| t == "AB12");
    assert!(typed(&run), "{:?}", run.texts());
    super::backup_kef_paper::plug(&mut run, true);
    super::backup_kef_paper::plug(&mut run, false);
    assert!(!typed(&run), "the line is emptied: {:?}", run.texts());
    assert!(line_shown(&run, 2), "line 1 stays: {:?}", run.texts());
    run.typed(lines.next().expect("line 2"));
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(line_shown(&run, 3), "line 2 is taken: {:?}", run.texts());
}
