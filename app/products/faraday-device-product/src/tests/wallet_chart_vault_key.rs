//! A wallet's chart loads a key an open vault keeps, run whole (`main`'s chart key node's Load
//! from vault).
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use faraday_strings::EN;

use super::coins_moved::{on_testnet, the_card_from_the_vault, wallets};
use super::{Run, go_to, has, with_a_vault_given};
use crate::{AppPress, Press};

fn load(p: &Press) -> bool {
    wallets(|w| matches!(w, faraday_wallets::Press::LoadFromVault { .. }))(p)
}

/// Settings' Remove every key: each key is kept in the open vault, so it goes with no hold asked.
fn keys_removed(run: &mut Run) {
    let bar = Press::App(AppPress::Open(crate::Page::Settings(
        faraday_settings::Page::Settings,
    )));
    if has(run, &bar) {
        run.touch(&bar);
    } else {
        go_to(run, faraday_device::Page::Home, faraday_home::Place::Files);
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Settings),
        ))));
    }
    run.rest();
    let remove = Press::Settings(faraday_settings::Press::RemoveEvery);
    run.scroll_to(&remove);
    run.touch(&remove);
    run.after_the_slide();
}

/// The Savings wallet's card from Wallets start.
fn the_card(run: &mut Run) {
    go_to(
        run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
        faraday_home::Place::Wallets,
    );
    run.rest();
    run.touch_where(wallets(|w| matches!(w, faraday_wallets::Press::Open(_))));
    run.rest();
}

/// Invariant: With the vault of the Savings wallet open and its key removed from the session, the wallet's chart offers Load from vault on that key's node, and its press loads the key, says which vault it came from, and offers it no more.
/// Regression: The chart offered no way to the key the open vault kept, so the wallet stayed short from its own page.
/// Owner: app
#[test]
fn the_chart_loads_a_key_the_open_vault_keeps() {
    let mut run = on_testnet(
        with_a_vault_given(
            faraday_testkit::savings_vault().unwrap_or_default(),
            (480, 640, 286),
            None,
        ),
        None,
    );
    the_card_from_the_vault(&mut run);
    let page = run.page_lines().join(" ");
    assert!(!page.contains(EN.glance_load_from_vault), "held: {page}");
    keys_removed(&mut run);
    the_card(&mut run);
    run.watch_text();
    run.bring_where(load);
    run.rest();
    // The note's words between the key and the vault (`{fp} … {vault}`).
    let from = EN.vaults_loaded_note.split("{}").nth(1).unwrap_or_default();
    let said = run.texts().join(" ");
    assert!(!from.is_empty() && said.contains(from), "{said}");
    the_card(&mut run);
    let page = run.page_lines().join(" ");
    assert!(!page.contains(EN.glance_load_from_vault), "{page}");
}
