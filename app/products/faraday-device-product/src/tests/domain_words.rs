//! A domain's refusal read on the screen that meets it, by drawn presses alone: the vault's
//! refusal of a put says one thing wherever a page meets it.

use faraday_backup_flow::Press as B;
use faraday_strings::EN;

use super::backup_flow_make::{forward, is_own};
use super::backup_flow_way_in::drawn;
use super::gpg_restore::{restored_into, type_back, typing_back};

/// Invariant: A key restored that an open vault already holds is refused under its lines in the vault's own words for a held key (the vault's name, then "already holds this key"), the same line every page says for a put a vault refuses for that, goes into no other vault of the plan, and the vault's button under the refusal shows that vault.
/// Regression: Each page that met the vault's refusal of a put worded it by itself, so a held key read as "This key is in X" here and "X already holds this key" on the BIP-85 and Silent Payments pages.
/// Owner: app
#[test]
fn a_key_restored_again_is_refused_in_the_vaults_words() {
    let (cert, paperkey) = faraday_testkit::gpg_held_to_restore().expect("the key gpg.kdbx holds");
    let mut run = typing_back(&cert, 2);
    type_back(&mut run, &paperkey);
    forward(&mut run);
    let said = EN.vault_holds_key.replace("{}", "GPG vault");
    assert!(
        drawn(&run, &said),
        "the held key is refused in the vault's words: {:?}",
        run.texts()
    );
    assert!(!drawn(&run, &restored_into(1)));
    // The vault's own button under the refusal shows that vault.
    run.touch_where(is_own(|b| matches!(b, B::ShowVault(_))));
    run.rest();
    assert!(run.draws_where(super::contents(|_| true)));
}
