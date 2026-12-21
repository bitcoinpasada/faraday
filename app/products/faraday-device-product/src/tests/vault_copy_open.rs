//! A copy of the open vault under another name, in Files, is that vault, run whole (`main`'s
//! `summary_of_file`): its menu views the open vault's contents, and asks no Unlock.

#![cfg(test)]

use std::path::Path;

use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Fixtures;
use faraday_port::event::Input;

use super::files_in_faraday_rows::{page, unlocked};
use super::{Run, files_press, go_to};
use crate::Press;

/// The product with the test vault in the Inbox twice, as `test.kdbx` and as `renamed.kdbx`.
fn with_two_copies() -> Run {
    let (w, h, dpi) = (480, 640, 286);
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(w, h, dpi);
    let vault = faraday_testkit::test_vault().unwrap_or_default();
    let inbox = ["test.kdbx", "renamed.kdbx"]
        .into_iter()
        .map(|name| {
            (
                faraday_text::Text::of(name),
                faraday_port::bytes::Bytes::new(vault.clone()),
            )
        })
        .collect();
    fixtures.carrying(faraday_port::storage::Carry {
        inbox,
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    Run::start_with(fixtures, w, h)
}

/// Invariant: With the vault unlocked from one of two files that hold it, each file's menu in Files offers View contents and no Unlock, and View contents shows the open vault's contents.
/// Regression: A copy of the open vault under another name was listed as a second, locked vault, and its Unlock ended in a refusal that the vault is open already.
/// Owner: app
#[test]
fn a_renamed_copy_of_the_open_vault_opens_its_contents() {
    let mut run = with_two_copies();
    unlocked(&mut run);
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    let mut menus: Vec<Press> = Vec::new();
    for hit in run.runtime.hits() {
        if files_press(|f| matches!(f, FilesPress::Menu(_)))(&hit.press)
            && !menus.contains(&hit.press)
        {
            menus.push(hit.press.clone());
        }
    }
    assert_eq!(menus.len(), 2, "both files are listed");
    for menu in menus {
        run.touch(&menu);
        run.rest();
        let unlock = files_press(|f| matches!(f, FilesPress::Offer(Offer::Unlock(_))));
        assert!(!run.draws_where(unlock), "no Unlock of an open vault");
        run.touch_where(files_press(|f| {
            matches!(f, FilesPress::Offer(Offer::ViewContents(_)))
        }));
        run.rest();
        assert_eq!(run.page(), page(faraday_vaults::ANCHORS[2]), "its contents");
        run.input(Input::Back);
        go_to(
            &mut run,
            faraday_device::Page::FILES,
            faraday_home::Place::Files,
        );
        run.rest();
    }
}
