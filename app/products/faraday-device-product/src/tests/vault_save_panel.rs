//! Save a key inside an open vault, by drawn presses, on the small panel: the
//! panel lists the key, its Save puts it in the vault, and the panel then says every key is there.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

#![cfg(test)]

use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;

use super::vaults_marks::{to_vaults, unlocked, vaults_at};
use super::{ORDINARY, contents, key_typed_on};

/// Invariant: In an open vault Save a bitcoin key lists the key the session holds and the vault does not; its Save takes the row away, the vault lists one key more and the panel says every key is in the vault.
/// Regression: The button drew a heading and nothing under it, so a key could not be saved from inside the vault.
/// Owner: app
#[test]
fn a_key_is_saved_from_inside_the_vault() {
    let mut run = key_typed_on(unlocked(vaults_at((480, 640, 286))), ORDINARY);
    to_vaults(&mut run);
    run.touch_where(|p| {
        matches!(
            p,
            crate::Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    });
    run.rest();
    run.scroll_where(contents(|c| matches!(c, Contents::Add)));
    run.touch_where(contents(|c| matches!(c, Contents::Add)));
    run.rest();
    let save = || contents(|c| matches!(c, Contents::SaveKey(_, _, false)));
    run.scroll_where(save());
    run.touch_where(save());
    run.rest();
    run.watch_text();
    assert!(!run.draws_where(save()), "the key's row is gone");
    assert!(
        run.page_lines()
            .join(" ")
            .contains(EN.vault_every_key_saved),
        "{:?}",
        run.page_lines()
    );
}
