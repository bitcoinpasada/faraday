//! Tools' GPG key tile with no vault open and no flow waiting asks first, as `main` does: Make a
//! key, Restore from a paperkey, Cancel (`docs/GPG-PAPERKEY.md` section 4.1).

use faraday_kernel::Tool;
use faraday_strings::EN;

use super::{AppPress, Press, Run, open_keys_page};

fn device(is: impl Fn(&faraday_device::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(d)) if is(d))
}

fn asks(run: &Run) -> bool {
    run.draws_where(device(|d| matches!(d, faraday_device::Press::GpgAsk(_))))
}

fn answer(run: &mut Run, press: faraday_device::GpgAskPress) {
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::GpgAsk(press),
    )));
    run.rest();
}

/// Invariant: The GPG key tile with no vault open and no key's flow waiting asks Make a key, Restore from a paperkey or Cancel before it does anything: Cancel puts the question away and begins nothing, Make a key begins the flow of GPG keys, and Restore from a paperkey shows the vault pages.
/// Regression: The tile began the flow of making a key at once, so a person who held a paperkey was never asked and had no way to restore one from Tools.
/// Owner: app
#[test]
fn the_gpg_key_tile_asks_before_it_makes_or_restores() {
    use faraday_device::GpgAskPress as A;
    let mut run = Run::start_at(1280, 800, 96);
    run.watch_text();
    open_keys_page(&mut run, Tool::GpgKey);
    assert!(asks(&run), "the question is up");
    let texts = run.texts();
    for label in [EN.vault_make_a_key, EN.gpg_restore_action, EN.vault_cancel] {
        assert!(texts.iter().any(|t| t == label), "{label}: {texts:?}");
    }
    answer(&mut run, A::Cancel);
    assert!(!asks(&run), "Cancel puts it away");
    assert!(
        !run.draws_where(device(|d| matches!(
            d,
            faraday_device::Press::Wallets(faraday_wallets_area::Press::BackupFlow(_))
        ))),
        "Cancel begins no flow"
    );
    open_keys_page(&mut run, Tool::GpgKey);
    answer(&mut run, A::Make);
    assert!(run.draws_where(device(|d| matches!(
        d,
        faraday_device::Press::Wallets(faraday_wallets_area::Press::BackupFlow(_))
    ))));
    let mut run = Run::start_at(1280, 800, 96);
    open_keys_page(&mut run, Tool::GpgKey);
    answer(&mut run, A::Restore);
    assert!(
        run.draws_where(|p| matches!(p, Press::Vaults(_))),
        "the vault pages show"
    );
}
