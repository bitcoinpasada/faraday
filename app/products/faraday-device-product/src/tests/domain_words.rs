//! A domain's refusal read on the screen that meets it, by drawn presses alone: the vault's
//! refusal of a put says one thing wherever a page meets it.

use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::gpg_restore::at_the_gpg_keys;
use super::{Contents, Run, gpg};

/// Restore from a paperkey pressed, the one public key of the sheet picked and each line of the
/// paperkey typed back.
fn typed_back(run: &mut Run, paperkey: &str) {
    run.touch_where(super::contents(|c| matches!(c, Contents::RestoreGpg)));
    run.touch(&gpg(faraday_gpg::Press::Pick(0)));
    for line in paperkey.lines() {
        run.typed(line);
        run.input(Input::Key(Key::Enter));
    }
}

/// Invariant: A key restored again, which the open vault already holds, is refused under Restore the key in the vault's own words for a held key (the vault's name, then "already holds this key"), the same line every page says for a put a vault refuses for that.
/// Regression: Each page that met the vault's refusal of a put worded it by itself, so a held key read as "This key is in X" here and "X already holds this key" on the BIP-85 and Silent Payments pages.
/// Owner: app
#[test]
fn a_key_restored_again_is_refused_in_the_vaults_words() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let mut run = at_the_gpg_keys(cert);
    typed_back(&mut run, &paperkey);
    run.touch(&gpg(faraday_gpg::Press::Restore));
    run.input(Input::Back);
    typed_back(&mut run, &paperkey);
    run.touch(&gpg(faraday_gpg::Press::Restore));
    run.watch_text();
    run.scroll_to(&gpg(faraday_gpg::Press::Restore));
    let said = EN.vault_holds_key.replace("{}", "");
    assert!(
        run.texts().iter().any(|t| t.contains(said.trim())),
        "the held key is refused in the vault's words: {:?}",
        run.texts()
    );
}
