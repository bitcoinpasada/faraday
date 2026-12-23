//! Vaults the boot import brought, unlocked on its sheet: each one's Load sheet, then the next
//! vault's field (`main`'s `import_unlocked`).

use faraday_port::event::{Input, Key};
use faraday_present::Pressed as _;

use super::inbox_loader::{imported_at, kit, pulled};
use super::{Contents, Run, contents};

/// The import's own passphrase field is on the screen.
fn field(run: &Run) -> bool {
    run.draws_where(|p| p.kind() == "faraday-boot-import.Submit")
}

/// The Load sheet of the vault just unlocked is on the screen.
fn load(run: &Run) -> bool {
    run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow)))
}

fn unlock(run: &mut Run) {
    for c in faraday_testkit::VAULT_PASSPHRASE.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.input(Input::Key(Key::Enter));
    run.settle();
    run.rest();
}

/// Invariant: Two vaults the boot import brought are asked for one after the other once the stick is out: the first unlocked offers what it holds to load, with the second's field not over it, and its Not now brings the second's field.
/// Regression: The next vault's field covered the Load sheet of the vault just unlocked, so its wallets were not offered at the import.
/// Owner: app
#[test]
fn each_imported_vault_offers_its_load_before_the_next_is_asked_for() {
    let vault = faraday_testkit::key_vault(super::ORDINARY).expect("a vault");
    let other =
        faraday_testkit::wallet_vault(super::ORDINARY, super::restore_load_wallet::DESCRIPTION)
            .expect("a vault");
    let kit = kit(
        "vault-load",
        &[("a.kdbx", vault.as_slice()), ("b.kdbx", other.as_slice())],
    );
    let mut run = imported_at(&kit, (1280, 1600, 160));
    pulled(&mut run);
    assert!(field(&run) && !load(&run), "{:?}", run.texts());
    unlock(&mut run);
    assert!(load(&run) && !field(&run), "{:?}", run.texts());
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.rest();
    assert!(field(&run) && !load(&run), "{:?}", run.texts());
    unlock(&mut run);
    assert!(load(&run) && !field(&run), "{:?}", run.texts());
}
