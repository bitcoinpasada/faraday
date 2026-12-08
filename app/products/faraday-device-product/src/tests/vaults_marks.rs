//! Vaults' list with one vault open: the session pane's rows carry what the vault holds ("In a
//! vault", "Words in a vault", "Not saved") and Save under a key not saved, which saves it into the
//! vault; each vault file's card offers View contents while it is open and Unlock while it is
//! locked. The small panel draws no pane, so no marks and no Save.

#![cfg(test)]

use faraday_present::SessionPress;
use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;
use faraday_vault_list::Press as ListPress;

use super::{ORDINARY, Run, contents, key_typed_on, open_the_vault, with_the_vault};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1366, 768, 96);

fn is_save(p: &Press) -> bool {
    matches!(
        p,
        Press::Vaults(faraday_vaults::Press::List(ListPress::SaveKey(..)))
    )
}

fn opens_a_file(p: &Press) -> bool {
    matches!(
        p,
        Press::Vaults(faraday_vaults::Press::List(ListPress::Open(_)))
    )
}

/// The test vault unlocked by its passphrase on a display of `size`, its Load sheet declined.
fn unlocked_at(size: (u16, u16, u16)) -> Run {
    let mut run = vaults_at(size);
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
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    run.rest();
    run
}

/// The test vault in Files on a display of `size`, on Vaults' list.
fn vaults_at(size: (u16, u16, u16)) -> Run {
    let mut run = with_the_vault(size);
    to_vaults(&mut run);
    run
}

/// Vaults' list, from the navigation where it is drawn, else from Home's place.
fn to_vaults(run: &mut Run) {
    let open = Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    )));
    if run.draws_where(|p| *p == open) {
        run.touch(&open);
    } else {
        // The small panel has no navigation: Back to Home, then its Vaults.
        let place = Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        )));
        for _ in 0..4 {
            if run.draws_where(|p| *p == place) {
                break;
            }
            run.input(faraday_port::event::Input::Back);
            run.rest();
        }
        run.touch(&place);
    }
    run.rest();
    run.watch_text();
}

fn shows(run: &Run, line: &str) -> bool {
    run.texts().iter().any(|t| t == line)
}

/// Invariant: With one vault open, a key loaded after it reads "Not saved" on its row of Vaults' pane with Save under it; Save writes the key into the vault, so the row reads "In a vault" and Save goes.
/// Regression: The marks drawn by no one, Save routed nowhere, or the marks not read again after the save, so the key kept reading "Not saved" with its Save.
/// Owner: app
#[test]
fn save_under_a_key_not_saved_puts_it_in_the_open_vault() {
    let mut run = key_typed_on(unlocked_at(WIDE), ORDINARY);
    to_vaults(&mut run);
    assert_eq!(run.page().0, "vaults.Vaults");
    assert!(shows(&run, EN.session_mark_not_saved), "{:?}", run.texts());
    assert!(!shows(&run, EN.session_mark_in_a_vault));
    run.touch_where(is_save);
    run.rest();
    assert!(!run.draws_where(is_save), "Save goes once the key is saved");
    assert!(shows(&run, EN.session_mark_in_a_vault), "{:?}", run.texts());
    assert!(!shows(&run, EN.session_mark_not_saved));
    // The key's row keeps its own press: it opens the key's details.
    let key = run
        .runtime
        .hits()
        .iter()
        .find(|h| {
            matches!(
                &h.press,
                Press::Vaults(faraday_vaults::Press::List(ListPress::Session(
                    SessionPress::Key(_)
                )))
            )
        })
        .map(|h| h.press.clone());
    assert!(key.is_some(), "the key's row keeps its press");
}

/// Invariant: With no vault open, Vaults' pane carries no vault marks and no Save, and the locked vault's card offers Unlock, which opens Unlock.
/// Regression: Marks or Save drawn with no vault to save into, or the card's button routed nowhere.
/// Owner: app
#[test]
fn a_locked_vault_gives_no_marks_and_its_card_unlocks() {
    let mut run = key_typed_on(vaults_at(WIDE), ORDINARY);
    to_vaults(&mut run);
    assert!(!run.draws_where(is_save));
    assert!(!shows(&run, EN.session_mark_not_saved));
    assert!(shows(&run, EN.vault_locked), "{:?}", run.texts());
    assert!(shows(&run, EN.vault_unlock));
    run.touch_where(opens_a_file);
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n));
}

/// Invariant: An open vault's card offers View contents, which opens its contents again.
/// Regression: The card of an open vault still offers Unlock, or its View contents opens Unlock again over an open vault.
/// Owner: app
#[test]
fn an_open_vaults_card_offers_view_contents() {
    let mut run = unlocked_at(WIDE);
    // Back from the contents Unlock opened is the list.
    run.input(faraday_port::event::Input::Back);
    run.rest();
    run.watch_text();
    assert_eq!(run.page().0, "vaults.Vaults");
    assert!(shows(&run, EN.vault_view_contents), "{:?}", run.texts());
    assert!(!shows(&run, EN.vault_unlock));
    run.touch_where(opens_a_file);
    run.rest();
    assert!(
        run.draws_where(contents(|_| true)),
        "View contents shows the vault's contents"
    );
}

/// Invariant: On the small panel Vaults' list draws no pane, so no vault marks and no Save, and it keeps its list: the open vault is a row that opens the file, not a card with View contents.
/// Regression: Save drawn on the small panel by the list itself, outside the session pane, or the wide tile's cards drawn in one column.
/// Owner: app
#[test]
fn the_small_panel_draws_no_save() {
    let mut run = key_typed_on(unlocked_at((480, 640, 286)), ORDINARY);
    to_vaults(&mut run);
    assert!(!run.draws_where(is_save));
    assert!(!shows(&run, EN.session_mark_not_saved));
    assert!(run.draws_where(opens_a_file));
    assert!(!shows(&run, EN.vault_view_contents));
}

/// Invariant: A key with a BIP-39 passphrase whose words the open vault holds without it reads "Words in a vault" with no Save, beside the same words' key without a passphrase, which reads "In a vault" once saved.
/// Regression: The passphrase key read "In a vault" though the vault cannot load it, or kept a Save that would write the same words again.
/// Owner: app
#[test]
fn a_key_with_a_passphrase_reads_words_in_a_vault() {
    let mut run = key_typed_on(unlocked_at(WIDE), ORDINARY);
    super::vanity_finds_on_passphrase(&mut run, 0);
    run.touch(&super::vanity_press(faraday_vanity::Press::Use));
    run.rest();
    to_vaults(&mut run);
    assert!(run.draws_where(is_save));
    for _ in 0..2 {
        if run.draws_where(is_save) {
            run.touch_where(is_save);
            run.rest();
        }
    }
    assert!(!run.draws_where(is_save), "no Save is left");
    assert!(shows(&run, EN.session_mark_in_a_vault), "{:?}", run.texts());
    assert!(
        shows(&run, EN.session_mark_words_in_a_vault),
        "{:?}",
        run.texts()
    );
}
