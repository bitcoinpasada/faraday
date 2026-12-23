//! Secrets the person gave, kept off the screen while their page is left and there again when
//! it is shown (A13): a passphrase typed for a vault key's load, one typed for an entry's Export
//! for KeePass, an entry half typed, and the Secret out sheet with the secret it holds. A lock wipes them (the owners'
//! own tests: the vault contents' and the device composite's; the leak flows).

use faraday_port::event::{Input, Key};
use faraday_present::Pressed as _;
use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;

use super::silent::{at_the_address_in, own};
use super::{
    ORDINARY, Run, at_the_keys_page, at_vaults, contents, open_the_vault, with_the_vault,
    with_typed_at,
};
use crate::{AppPress, Page, Press};

/// What the passphrase typed is: never drawn while its eye is shut.
const PASS: &str = "hunter2";

fn shows(run: &mut Run, line: &str) -> bool {
    run.rest();
    run.texts().iter().any(|t| t.contains(line))
}

/// The record's page again, by the way a person comes back: Vaults, the open vault, the kind
/// `kind` and its first record.
fn back_to_the_record(run: &mut Run, kind: usize) {
    let open = Press::App(AppPress::Open(Page::Vaults(faraday_vaults::Page::Vaults)));
    if run.draws_where(|p| *p == open) {
        run.touch(&open);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))));
    }
    run.rest();
    open_the_vault(run);
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Kind(k) if *k == kind)));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
}

/// Escape, a press at a time, until Home is shown: the item, the vault and the list each left
/// by Back.
fn escape_home(run: &mut Run) {
    let home = faraday_home::ANCHORS[0];
    for _ in 0..6 {
        if run.page() == (home.scope, home.n) {
            break;
        }
        run.input(Input::Key(Key::Escape));
        run.rest();
    }
    assert_eq!(run.page(), (home.scope, home.n), "Home is shown");
}

/// Invariant: A passphrase typed in a vault key's Load with a passphrase is masked, is not drawn while the person is away from the vault pages, and is there again on the key's page when they come back: its eye shows what was typed.
/// Regression: Leaving the key's page wiped the passphrase typed for its load, so the person coming back typed it again (A13).
/// Owner: app
#[test]
fn a_load_passphrase_is_kept_while_its_key_is_left() {
    let mut run = at_the_keys_page();
    run.watch_text();
    let ask = contents(|c| matches!(c, Contents::LoadWithPassphrase));
    run.scroll_where(&ask);
    assert!(
        run.draws_where(&ask),
        "the key offers Load with a passphrase"
    );
    run.touch_where(&ask);
    run.rest();
    // Its Cancel: Load is offered only once something is typed.
    let load = contents(|c| matches!(c, Contents::PassCancel));
    assert!(
        run.draws_where(&load),
        "the prompt is up: {:?}",
        run.texts()
    );
    run.typed(PASS);
    assert!(!shows(&mut run, PASS), "masked");
    escape_home(&mut run);
    assert!(!run.draws_where(&load) && !shows(&mut run, PASS));
    back_to_the_record(&mut run, 0);
    assert!(run.draws_where(&load), "the prompt is up again on its key");
    assert!(!shows(&mut run, PASS), "masked as it was");
    let eye = contents(|c| matches!(c, Contents::Pass(faraday_pass_field::Press::Eye)));
    run.scroll_where(&eye);
    run.touch_where(&eye);
    assert!(
        shows(&mut run, PASS),
        "what was typed is there: {:?}",
        run.texts()
    );
}

/// Invariant: The passphrase typed in an entry's Export for KeePass is masked, is not drawn while the person is away from the vault pages, and is there again on the entry's page when they come back: its eye shows what was typed.
/// Regression: Leaving the entry's page wiped the passphrase typed for its export, so the person coming back typed it twice again (A13).
/// Owner: app
#[test]
fn an_export_passphrase_is_kept_while_its_entry_is_left() {
    let mut run = at_vaults();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    run.watch_text();
    let export = contents(|c| matches!(c, Contents::ExportKdbx));
    run.scroll_where(&export);
    assert!(
        run.draws_where(&export),
        "the entry offers Export for KeePass"
    );
    run.touch_where(&export);
    run.rest();
    let cancel = contents(|c| matches!(c, Contents::ExportCancel));
    run.scroll_where(&cancel);
    assert!(
        run.draws_where(&cancel),
        "the prompt is up: {:?}",
        run.texts()
    );
    run.typed(PASS);
    assert!(!shows(&mut run, PASS), "masked");
    escape_home(&mut run);
    assert!(!run.draws_where(&cancel) && !shows(&mut run, PASS));
    back_to_the_record(&mut run, 2);
    run.scroll_where(&cancel);
    assert!(
        run.draws_where(&cancel),
        "the prompt is up again on its entry"
    );
    assert!(!shows(&mut run, PASS), "masked as it was");
    let eye = contents(|c| matches!(c, Contents::Pass(faraday_pass_field::Press::Eye)));
    run.scroll_where(&eye);
    run.touch_where(&eye);
    assert!(
        shows(&mut run, PASS),
        "what was typed is there: {:?}",
        run.texts()
    );
}

/// Invariant: An entry being edited when the person goes to another page of the app is off the screen there, and is up again on the vault with what was typed when they come back, and its Save saves that entry.
/// Regression: The vault shown again gave the form up without a word, so the entry was typed again (A13).
/// Owner: app
#[test]
fn an_entry_half_typed_is_up_again_when_its_vault_is_shown_again() {
    // A wide window, where the navigation is drawn beside the form.
    let mut run = with_the_vault((1366, 768, 96));
    run.watch_text();
    let vaults = Press::App(AppPress::Open(Page::Vaults(faraday_vaults::Page::Vaults)));
    run.touch(&vaults);
    run.rest();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    let edit = contents(|c| matches!(c, Contents::Edit));
    run.scroll_where(&edit);
    run.touch_where(&edit);
    run.rest();
    run.typed("Renamed");
    let save = contents(|c| matches!(c, Contents::FormSave));
    assert!(shows(&mut run, "EmailRenamed"), "{:?}", run.texts());
    run.touch(&Press::App(AppPress::Open(Page::Settings(
        faraday_settings::Page::Settings,
    ))));
    run.rest();
    assert!(!run.draws_where(&save) && !shows(&mut run, "EmailRenamed"));
    run.touch(&vaults);
    run.rest();
    open_the_vault(&mut run);
    assert!(shows(&mut run, "EmailRenamed"), "{:?}", run.texts());
    run.scroll_where(&save);
    run.touch_where(&save);
    run.rest();
    assert!(!run.draws_where(&save), "saved: {:?}", run.texts());
    assert!(shows(&mut run, "EmailRenamed"), "{:?}", run.texts());
}

/// Invariant: The Secret out sheet up over a page goes off the screen when the person leaves the page (the sheet covers the navigation: the mouse's Forward), and is up again, with the same secret, when they come back.
/// Regression: Leaving the page wiped the secret on the sheet, so the person made it again (A13); or the sheet stayed drawn over the next page.
/// Owner: app
#[test]
fn the_secret_sheet_is_kept_while_its_page_is_left() {
    // A wide window, where the navigation is drawn beside the page.
    let mut run = at_the_address_in(with_typed_at((1366, 768, 96), ORDINARY));
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    let page = run.page();
    // Settings and Back to the page: Forward would show Settings again.
    let away_to = Press::App(AppPress::Open(Page::Settings(
        faraday_settings::Page::Settings,
    )));
    run.touch(&away_to);
    run.rest();
    let away = run.page();
    assert_ne!(away, page, "Settings is shown");
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), page);
    run.touch_where(|p| *p == own(faraday_silent::Press::ScanOut));
    assert!(
        shows(&mut run, EN.silent_a_silent_payments),
        "the sheet is up"
    );
    run.input(Input::Forward);
    run.rest();
    assert_eq!(run.page(), away, "the page is left");
    assert!(
        !shows(&mut run, EN.silent_a_silent_payments),
        "the page away draws none of the sheet"
    );
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), page, "back on the page");
    assert!(
        shows(&mut run, EN.silent_a_silent_payments),
        "the sheet is up again: {:?}",
        run.texts()
    );
}
