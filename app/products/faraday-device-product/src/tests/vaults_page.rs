//! Vaults as a menu page: the session pane in Vaults' mode at the left of the list on a wide
//! window, the open key's details in the tile's place, and the one search.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

#![cfg(test)]

use faraday_port::event::{Input, Key};
use faraday_present::{SearchPress, SessionPress};
use faraday_vault_list::Press as ListPress;

use super::{ORDINARY, Run, key_typed_on, vanity_searched_on, with_the_vault};
use crate::{AppPress, Press};

/// The drawn press of a row of the pane on Vaults' list that `want` picks.
fn row(run: &Run, want: fn(&SessionPress) -> bool) -> Option<Press> {
    run.runtime
        .hits()
        .iter()
        .find(|h| {
            matches!(&h.press, Press::Vaults(faraday_vaults::Press::List(ListPress::Session(s))) if want(s))
        })
        .map(|h| h.press.clone())
}

/// A run with a key loaded and a vault file in Files, on Vaults' list.
fn on_vaults(size: (u16, u16, u16), wallet: bool) -> Run {
    let mut run = vanity_searched_on(key_typed_on(with_the_vault(size), ORDINARY), 'q');
    if wallet {
        run.touch(&super::vanity_press(faraday_vanity::Press::Use));
        run.rest();
    }
    let open = Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    )));
    if run.draws_where(|p| *p == open) {
        run.touch(&open);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))));
    }
    run.rest();
    run.watch_text();
    run
}

fn offered(run: &Run) -> bool {
    row(run, |s| matches!(s, SessionPress::Use(..))).is_some()
}

/// Invariant: On a wide window Vaults' list shows the session's keys in the pane at its left; a key's row opens its details in the tile's place with the page staying on Vaults, a second press closes them, and Back closes them before it leaves the page.
/// Regression: Vaults declares no pane, so its keys are not drawn; or its key row is routed nowhere, or opens its details on another page, or Back leaves Vaults with the details open.
/// Owner: app
#[test]
fn vaults_pane_opens_a_keys_details_and_back_closes_them() {
    let mut run = on_vaults((1366, 768, 96), false);
    let page = run.page();
    assert_eq!(page.0, "vaults.Vaults");
    let key = row(&run, |s| matches!(s, SessionPress::Key(_))).expect("a key row in the pane");
    assert!(!offered(&run), "no details before a press");
    run.touch(&key);
    run.rest();
    assert_eq!(run.page(), page);
    assert!(offered(&run), "the key's details stand open");
    run.touch(&key);
    run.rest();
    assert!(!offered(&run), "a second press closes them");
    run.touch(&key);
    run.rest();
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), page, "Back closes the details first");
    assert!(!offered(&run));
}

/// Invariant: A wallet's row in Vaults' pane opens the wallet's page.
/// Regression: Vaults' pane rows are drawn but a wallet's press is dropped by the root.
/// Owner: app
#[test]
fn vaults_pane_wallet_row_opens_the_wallet() {
    let mut run = on_vaults((1366, 768, 96), true);
    let wallet = row(&run, |s| matches!(s, SessionPress::Wallet(_))).expect("a wallet row");
    let before = run.page();
    run.touch(&wallet);
    run.rest();
    assert_ne!(run.page(), before);
    assert!(run.page().0.starts_with("wallets."));
}

/// Invariant: Words typed on Vaults' list reach the one search, as on Home, and are drawn in it.
/// Regression: Vaults' typing goes to the vault owner only, so the search the page declares is never filled.
/// Owner: app
#[test]
fn words_typed_on_vaults_reach_the_search() {
    let mut run = on_vaults((1366, 768, 96), false);
    assert!(
        run.runtime
            .hits()
            .iter()
            .any(|h| matches!(&h.press, Press::Vaults(faraday_vaults::Press::List(ListPress::Session(SessionPress::Search(SearchPress::Focus)))))
                || matches!(&h.press, Press::App(AppPress::Device(p)) if matches!(faraday_device::Msg::from(p.clone()), faraday_device::Msg::Find(SearchPress::Focus)))),
        "the search is drawn"
    );
    for c in "zq".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    assert_eq!(run.page().0, "vaults.Vaults");
    assert!(
        run.texts().iter().any(|t| t.contains("zq")),
        "typed words stand in the search"
    );
}
