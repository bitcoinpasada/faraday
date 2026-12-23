//! Check a signer's seed loaded from an open vault, run whole (`main`'s seed sheet's **Open a
//! vault**, `signer_seed_from_vault`).
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use faraday_strings::EN;

use super::coins_moved::on_testnet;
use super::secure_boot_keys::to_vaults;
use super::signer_check::{
    ABANDON_FP, DEMO_SENT, ENTRY_PAGE, RANDOM_NONCE, SIGNER_PAGE, filled, on_page, open_from_check,
    scrolled_to, shows, signer,
};
use super::vault_rekey::unlock;
use super::{Contents, contents, has, open_the_vault, with_vaults_given};
use crate::{AppPress, Page, Press};

/// Add a key's Load from vault.
fn load_from_vault(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Keys(
            faraday_keys_area::Press::AddKey(faraday_add_key::Press::LoadFromVault(_))
        )))
    )
}

/// Invariant: With a vault open that keeps the seed of a key that signed, Load the seed offers Load from vault, and its press loads that seed, says which vault it came from, and brings the person back to the Result made again with the key.
/// Regression: Check a signer's seed step had no way to the seed an open vault keeps, so it had to be typed again.
/// Owner: app
#[test]
fn the_seed_step_loads_the_seed_an_open_vault_keeps() {
    let vault = faraday_testkit::key_vault(super::SEED_WORDS).unwrap_or_default();
    let mut run = on_testnet(
        with_vaults_given(
            vec![
                ("sent.psbt", DEMO_SENT.as_bytes().to_vec()),
                ("returned.psbt", RANDOM_NONCE.as_bytes().to_vec()),
                ("key.kdbx", vault),
            ],
            (480, 640, 286),
            None,
        ),
        None,
    );
    to_vaults(&mut run);
    open_the_vault(&mut run);
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    run.touch_where(unlock());
    run.rest();
    let not_now = contents(|c| matches!(c, Contents::LoadNotNow));
    if run.draws_where(&not_now) {
        run.touch_where(not_now);
        run.rest();
    }
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(&run, &home) {
        run.touch(&home);
        run.rest();
    }
    open_from_check(&mut run);
    let none = filled(EN.signer_nonces_none, &["73c5da0a"]);
    assert!(
        scrolled_to(&mut run, 40, |t| t == none),
        "the Result names the key not loaded: {:?}",
        run.texts()
    );
    run.touch(&signer(faraday_decode::SignerPress::LoadSeed(ABANDON_FP)));
    run.rest();
    assert!(on_page(&run, ENTRY_PAGE), "Load the seed opens Add a key");
    run.watch_text();
    run.bring_where(load_from_vault);
    run.rest();
    assert!(
        on_page(&run, SIGNER_PAGE),
        "the seed loaded goes back to the Result: {:?}",
        run.texts()
    );
    // The note's words between the key and the vault (`{fp} … {vault}`).
    let from = EN.vaults_loaded_note.split("{}").nth(1).unwrap_or_default();
    let said = run.texts().join(" ");
    assert!(!from.is_empty() && said.contains(from), "{said}");
    let counted = filled(EN.signer_nonces_of, &["0", "1"]);
    assert!(
        scrolled_to(&mut run, 40, |t| t == counted),
        "the Result is made again with the key: {:?}",
        run.texts()
    );
    assert!(!shows(&run, &none), "{:?}", run.texts());
}
