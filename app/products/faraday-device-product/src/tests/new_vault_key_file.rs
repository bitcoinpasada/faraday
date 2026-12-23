//! A key file on Make a new vault, by drawn presses: Add a key file opens its dialog with the
//! warning and the two ways; Make a key file names the file Create will write, the vault's own
//! free name; Choose a file lists the files of Files that are not vaults; Remove key file, Cancel,
//! Escape and Back leave the form as a person expects.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

#![cfg(test)]

use std::path::Path;

use faraday_fixture_adapters::Fixtures;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::{EN, fill};
use faraday_vault_list::{Card, CreatePress, Press as ListPress};

use super::Run;
use crate::{AppPress, Press};

fn own(press: CreatePress) -> Press {
    Press::Vaults(faraday_vaults::Press::List(ListPress::Flow(
        FlowPress::Own(press),
    )))
}

fn is_own(want: fn(&CreatePress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Vaults(faraday_vaults::Press::List(ListPress::Flow(FlowPress::Own(c)))) if want(c))
}

/// The small panel with the test vault in the Outbox as `test.kdbx` and a file in the Inbox
/// (a PSBT: the Inbox keeps no carried file that may hold a secret), at Make a new vault opened from the vault list by its drawn New vault.
fn at_new_vault() -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.randomness([9; 32]);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![(
            faraday_text::Text::of("spend.psbt"),
            faraday_port::bytes::Bytes::new(
                faraday_testkit::unsigned(&faraday_testkit::kits().remove(1)).unwrap_or_default(),
            ),
        )],
        outbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 480, 640);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    run.touch(&Press::Vaults(faraday_vaults::Press::List(
        ListPress::Create,
    )));
    run.watch_text();
    run
}

fn shows(run: &Run, line: &str) -> bool {
    run.texts().iter().any(|t| t.contains(line))
}

fn press(run: &mut Run, p: CreatePress) {
    run.touch(&own(p));
    run.rest();
}

fn dialog_up(run: &Run) -> bool {
    run.draws_where(is_own(|c| matches!(c, CreatePress::KeyCancel)))
}

/// Invariant: Add a key file opens a dialog with the warning and Make a key file; once pressed the dialog goes and the form names the key file Create will write after the vault's own free name ("test-2" beside a "test.kdbx" already held), with Remove key file, which takes it away.
/// Regression: Make a new vault drew no way to a key file at all; and the Create key file chip showed a name the file would not get (main be8683f90).
/// Owner: app
#[test]
fn make_a_key_file_names_the_file_create_will_write() {
    let mut run = at_new_vault();
    press(&mut run, CreatePress::Card(Card::Name));
    for c in "test".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    assert!(!dialog_up(&run));
    press(&mut run, CreatePress::KeyAsk);
    assert!(dialog_up(&run), "{:?}", run.texts());
    assert!(shows(&run, EN.vault_make_key_file), "{:?}", run.texts());
    press(&mut run, CreatePress::KeyMake);
    assert!(!dialog_up(&run), "Make closes the dialog");
    let made = fill(EN.vault_keyx_made_at_create, &["test-2"]);
    // The keyboard is up for the name: the card is scrolled to what stands under its boxes.
    run.scroll_to(&own(CreatePress::KeyNone));
    assert!(shows(&run, &made), "{:?}", run.texts());
    press(&mut run, CreatePress::KeyNone);
    run.scroll_to(&own(CreatePress::KeyAsk));
    assert!(!shows(&run, &made), "{:?}", run.texts());
    assert!(run.draws_where(|p| *p == own(CreatePress::KeyAsk)));
}

/// Invariant: Choose a file lists the files of Files that are not vaults; the one pressed stands under the passphrases by its name; Cancel, Escape and Back close the dialog with the form as it was and Make a new vault still up.
/// Regression: Make a new vault drew no way to a key file, so a vault could not be made to need one; a key left a dialog with the form behind it.
/// Owner: app
#[test]
fn choose_a_file_lists_files_and_every_way_out_keeps_the_form() {
    let mut run = at_new_vault();
    let page = run.page();
    press(&mut run, CreatePress::KeyAsk);
    press(&mut run, CreatePress::KeyCancel);
    assert!(!dialog_up(&run));
    assert_eq!(run.page(), page);
    press(&mut run, CreatePress::KeyAsk);
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(!dialog_up(&run), "Escape is Cancel");
    assert_eq!(run.page(), page);
    press(&mut run, CreatePress::KeyAsk);
    run.input(Input::Back);
    run.rest();
    assert!(!dialog_up(&run), "Back is Cancel");
    assert_eq!(run.page(), page, "Back leaves the form up");

    press(&mut run, CreatePress::KeyAsk);
    press(&mut run, CreatePress::KeyChoose);
    assert!(shows(&run, "spend.psbt"), "{:?}", run.texts());
    run.touch_where(is_own(|c| matches!(c, CreatePress::KeyFile(..))));
    run.rest();
    assert!(!dialog_up(&run));
    assert!(shows(&run, "spend.psbt"), "{:?}", run.texts());
    press(&mut run, CreatePress::KeyNone);
    assert!(!shows(&run, "spend.psbt"), "{:?}", run.texts());
}
