//! A vault page with a stick in, by presses alone: the frame asks for the stick out on a page that
//! takes a secret, with nothing held too (`docs/KEYS.md`, "One stick gate, at the input route").
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use std::path::Path;

use faraday_fixture_adapters::Fixtures;
use faraday_strings::EN;

use super::backup_kef_paper::{plug, pull_sheet};
use super::{Kit, Run, open_the_vault};
use crate::{AppPress, Press};

/// The device with the test vault in Files and nothing held, the stick of `kit` in, on the list
/// of vaults.
fn at_the_vaults_with_a_stick_in(kit: &Path) -> Run {
    let mut fixtures = Fixtures::device(kit);
    fixtures.display_of(1024, 600, 170);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1024, 600);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    run
}

/// "Remove the stick to keep working" is drawn.
fn asked_out(run: &Run) -> bool {
    let line = faraday_text::Text::fill(EN.notices_remove_medium, &[EN.medium_stick_inline]);
    run.texts().iter().any(|t| t == line.as_str())
}

/// Invariant: With a stick in and nothing held, the list of vaults asks nothing, and Unlock, which takes a passphrase, and Make a new vault stand under "Remove the stick to keep working" until the stick is out.
/// Regression: A vault page declared no typing, so the notice stood there only while the session held something, and Unlock's field took no key with no word of why.
/// Owner: app
#[test]
fn a_vault_page_that_takes_a_secret_asks_for_the_stick_out_with_nothing_held() {
    let kit = Kit::with_an_empty_stick();
    let mut run = at_the_vaults_with_a_stick_in(&kit.0);
    assert!(!asked_out(&run), "the list: {:?}", run.texts());
    open_the_vault(&mut run);
    run.rest();
    assert!(asked_out(&run), "Unlock: {:?}", run.texts());
    run.input(faraday_port::event::Input::Back);
    run.rest();
    assert!(!asked_out(&run), "the list again: {:?}", run.texts());
    run.touch(&Press::Vaults(faraday_vaults::Press::List(
        faraday_vault_list::Press::Create,
    )));
    run.rest();
    assert!(asked_out(&run), "Make a new vault: {:?}", run.texts());
    plug(&mut run, false);
    assert!(!asked_out(&run), "the stick is out: {:?}", run.texts());
}

/// Invariant: Unlock pressed with a stick in opens the Pull sheet and refuses nothing on the page; with the stick out the press carries on, so Unlock, its box still empty, asks for the passphrase, and the passphrase typed then opens the vault.
/// Regression: Unlock pressed with a stick in answered "Remove the stick to unlock" in a line on the page, and the person pressed it again once the stick was out.
/// Owner: app
#[test]
fn unlock_pressed_with_a_stick_in_waits_under_the_pull_sheet() {
    let kit = Kit::with_an_empty_stick();
    let mut run = at_the_vaults_with_a_stick_in(&kit.0);
    open_the_vault(&mut run);
    run.rest();
    let unlock = Press::Vaults(faraday_vaults::Press::Unlock(
        faraday_vault_unlock::Press::Unlock,
    ));
    run.touch(&unlock);
    run.rest();
    assert!(pull_sheet(&run), "the Pull sheet: {:?}", run.texts());
    let refused = faraday_text::Text::fill(EN.vaults_remove_to_unlock, &[EN.medium_stick_inline]);
    assert!(!run.texts().iter().any(|t| t == refused.as_str()));
    plug(&mut run, false);
    assert!(!pull_sheet(&run), "it goes with the stick");
    assert!(
        run.texts()
            .iter()
            .any(|t| t == EN.vaults_type_the_passphrase),
        "the press carried on: {:?}",
        run.texts()
    );
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    run.touch(&unlock);
    run.rest();
    let contents = faraday_vaults::ANCHORS[2];
    assert_eq!(
        run.page(),
        (contents.scope, contents.n),
        "{:?}",
        run.texts()
    );
}
