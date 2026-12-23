//! A key loaded by its words and then met in a vault written on an online computer
//! (`docs/VAULT.md`, `main`'s `note_made_online_keys`).

#![cfg(test)]

use faraday_strings::EN;

use super::backup_vault_save::vault_unlocked;
use super::{ORDINARY, caution_up, key_typed_on, with_vaults_given};

/// Invariant: A key typed in as words brings up no caution, and once a vault whose record of those words was written on an online computer is unlocked, with nothing loaded from it, the caution says the key was made on an online computer.
/// Regression: Only a key loaded from the record took the mark, so one in the session already was used as if no online computer had held it.
/// Owner: app
#[test]
fn a_key_here_takes_the_online_mark_of_a_vault_unlocked_after_it() {
    let vault = faraday_testkit::online_key_vault(ORDINARY).unwrap_or_default();
    let files = vec![("online.kdbx", vault)];
    let run = key_typed_on(
        with_vaults_given(files, (1366, 768, 96), Some([7; 32])),
        ORDINARY,
    );
    assert!(!caution_up(&run), "an ordinary key: {:?}", run.texts());
    let mut run = vault_unlocked(run);
    run.watch_text();
    run.rest();
    assert!(caution_up(&run), "{:?}", run.texts());
    // The heading may break over two lines.
    let page = run.texts().join(" ");
    assert!(page.contains(EN.published_online_head), "{page}");
}
