//! Vaults the boot import brought, unlocked on its sheet: each one's Load sheet, then the next
//! vault's field (`main`'s `import_unlocked`).

use faraday_port::event::{Input, Key};
use faraday_present::Pressed as _;

use super::inbox_loader::{imported_at, kit, pulled};
use super::{Contents, Run, contents};

/// The words of a second key, no public sample.
const OTHER: &str = "forum undo fragile fade shy sign arrest garment culture tube off merit";

/// The import's own passphrase field is on the screen.
fn field(run: &Run) -> bool {
    run.draws_where(|p| p.kind() == "faraday-boot-import.Submit")
}

/// The Load sheet of the vault just unlocked is on the screen.
fn load(run: &Run) -> bool {
    run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow)))
}

/// The page of the wallet the vault kept is the one shown.
fn on_wallets(run: &Run) -> bool {
    let there = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Wallets,
    ));
    run.page() == (there.scope, there.n)
}

fn unlock(run: &mut Run) {
    for c in faraday_testkit::VAULT_PASSPHRASE.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.input(Input::Key(Key::Enter));
    run.settle();
    run.rest();
}

/// The boot import of `files`, its stick pulled: the first vault's field is up.
fn asked(tag: &str, files: &[(&str, &[u8])]) -> Run {
    let kit = kit(tag, files);
    let mut run = imported_at(&kit, (1280, 1600, 160));
    pulled(&mut run);
    assert!(field(&run) && !load(&run), "{:?}", run.texts());
    run
}

/// Invariant: Two vaults the boot import brought are asked for one after the other once the stick is out: the first unlocked offers what it holds to load over the page the import is on, with the second's field not up and nothing typed kept for it, and Not now or Load brings the second's field; the last one's sheet ends the import.
/// Regression: The vault just unlocked offered nothing at the import, and the next vault's field came at once.
/// Owner: app
#[test]
fn each_imported_vault_offers_its_load_before_the_next_is_asked_for() {
    let vault = faraday_testkit::key_vault(super::ORDINARY).expect("a vault");
    for loads in [false, true] {
        // Its key is none of the wallet's, so there is more than one thing to ask of.
        let other = faraday_testkit::wallet_vault(OTHER, super::restore_load_wallet::DESCRIPTION)
            .expect("a vault");
        let mut run = asked(
            if loads { "vault-load" } else { "vault-not-now" },
            &[("a.kdbx", vault.as_slice()), ("b.kdbx", other.as_slice())],
        );
        unlock(&mut run);
        assert!(load(&run) && !field(&run), "{:?}", run.texts());
        // Typed under the sheet, a character goes to no field: the next vault's is opened with its
        // own passphrase alone.
        run.input(Input::Key(Key::Char('x')));
        if loads {
            run.touch_where(contents(|c| matches!(c, Contents::LoadTicked)));
        } else {
            run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
        }
        run.settle();
        run.rest();
        assert!(field(&run) && !load(&run), "{:?}", run.texts());
        unlock(&mut run);
        assert!(load(&run) && !field(&run), "{:?}", run.texts());
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
        run.rest();
        assert!(!field(&run) && !load(&run), "{:?}", run.texts());
    }
}

/// Invariant: An imported vault with nothing to ask holds up nothing: one that keeps nothing to load, and one of a single wallet that loads by itself, each bring the next vault's field; at the import's end the wallets page is up, on the wallet that loaded.
/// Regression: The import waited for a Load sheet that never came, or that closed by itself, and its next vault was never asked for, or the import ended on the page it began on with its wallet loaded.
/// Owner: app
#[test]
fn an_imported_vault_with_nothing_to_ask_brings_the_next() {
    let empty = faraday_testkit::empty_vault("Empty", 0x31).expect("a vault");
    let wallet =
        faraday_testkit::wallet_vault(super::ORDINARY, super::restore_load_wallet::DESCRIPTION)
            .expect("a vault");
    let last = faraday_testkit::key_vault(OTHER).expect("a vault");
    let mut run = asked(
        "vault-nothing",
        &[
            ("a.kdbx", empty.as_slice()),
            ("b.kdbx", wallet.as_slice()),
            ("c.kdbx", last.as_slice()),
        ],
    );
    for next in ["b.kdbx", "c.kdbx"] {
        unlock(&mut run);
        assert!(field(&run) && !load(&run), "{:?}", run.texts());
        assert!(run.texts().iter().any(|t| t == next), "{:?}", run.texts());
    }
    unlock(&mut run);
    assert!(load(&run) && !on_wallets(&run), "{:?}", run.texts());
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.rest();
    assert!(on_wallets(&run), "{:?}", run.texts());
}
