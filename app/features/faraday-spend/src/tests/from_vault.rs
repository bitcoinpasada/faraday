//! Load from vault at Signers: the open vault's record offered and asked for is the wallet's own
//! key, never another key of its fingerprint.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{Change, LoadVaultKey};
use faraday_kernel::vaults::{self, VaultKey, VaultKeys};
use faraday_kernel::{AnyChange, Edits, WalletId};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_testkit::{VAULT_PASSPHRASE, kits, test_seeds, test_vault};

use crate::Press;
use crate::finish_tests::{P, at_signers, frame, touch};

/// Two open vaults, each with a key record of the same fingerprint, as the vault owner read them.
struct Shelf(OpenVaults, Vec<VaultKeys>);

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn vault_keys(&self) -> &[VaultKeys] {
        &self.1
    }
    fn current(&self) -> Option<VaultId> {
        None
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// The Savings spend's view, its first key here, with two vaults open that each keep a record of
/// the second key's fingerprint: each vault's id, the fingerprint, and the wallet.
fn view(wallets_own: [bool; 2]) -> (TestView, Vec<VaultId>, Fingerprint, WalletId) {
    let tv = || {
        TestView::demo()
            .with_selftest_passed()
            .with_key(test_seeds()[0])
            .with_loaded_wallet(kits()[0].clone())
    };
    let (wallet, fp) = {
        let tv = tv();
        let w = &tv.ctx().view.session.wallets()[0];
        (w.id, w.policy.keys()[1].fingerprint().expect("an origin"))
    };
    let mut store = OpenVaults::default();
    let mut read = Vec::new();
    for own in wallets_own {
        let file = test_vault().expect("the test vault");
        let Ok((vault, _)) = store.unlock(test_compute(), file, VAULT_PASSPHRASE) else {
            panic!("the vault opens")
        };
        read.push(VaultKeys {
            vault,
            version: store.version(vault),
            name: faraday_port::Text::of("Vault"),
            keys: vec![VaultKey {
                record: 0,
                fingerprint: fp,
                no_passphrase: false,
            }],
            wallet_keys: if own { vec![(0, wallet)] } else { Vec::new() },
        });
    }
    let ids = read.iter().map(|r| r.vault).collect();
    (
        tv().with_vaults(Box::new(Shelf(store, read))),
        ids,
        fp,
        wallet,
    )
}

const SIZE: (u16, u16) = (1000, 1400);

/// Invariant: At Signers a vault's key of a missing key's fingerprint that is another key is not offered: the row says the key is not here and takes no Load from vault, and the press sent anyway asks the session for nothing.
/// Regression: Load from vault matched a vault's key by its four-byte fingerprint alone, so another key loaded and counted as the wallet's.
/// Owner: app
#[test]
fn a_vaults_other_key_of_the_fingerprint_is_not_offered() {
    let (tv, _, fp, _) = view([false, false]);
    let mut flow = at_signers(&tv);
    let (presses, texts) = frame(&flow, &tv, SIZE);
    let load: P = FlowPress::Own(Press::LoadFromVault(fp));
    assert!(!presses.contains(&load));
    assert!(
        !texts.iter().any(|t| t == EN.step_load_from_vault),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t == EN.step_not_here), "{texts:?}");
    let sent = faraday_kernel::route::<crate::Spend>(&mut flow, load.into(), &tv.ctx());
    assert!(seen(sent).changes.is_empty());
}

/// Invariant: With another key of the fingerprint in the first open vault and the wallet's own in the second, Signers offers Load from vault and its press asks the session for the second vault's record, for this wallet.
/// Regression: Only the first open vault that keeps the fingerprint was looked at, so the wallet's own key could not be loaded.
/// Owner: app
#[test]
fn the_wallets_own_key_is_found_in_the_second_vault() {
    let (tv, vaults, fp, wallet) = view([false, true]);
    let mut flow = at_signers(&tv);
    let load: P = FlowPress::Own(Press::LoadFromVault(fp));
    let fx = touch(&mut flow, &tv, SIZE, &load);
    let asked = seen(fx).changes.into_iter().next().expect("a change");
    let AnyChange::Session(Change::LoadVaultKey(LoadVaultKey {
        vault,
        fingerprint,
        wallet: of,
        ..
    })) = faraday_app_test::changed(asked).0
    else {
        panic!("the session is asked for the key")
    };
    assert_eq!((vault, fingerprint, of), (vaults[1], fp, Some(wallet)));
}
