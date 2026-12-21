//! A key node of the chart offers the key an open vault keeps (`main`'s chart key node's way in):
//! Load from vault for the wallet's own key while it is short, else Load with a passphrase where an
//! open vault keeps a seed with none.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{Change, LoadVaultKey};
use faraday_kernel::vaults::{self, VaultKey, VaultKeys};
use faraday_kernel::{AnyChange, Edits, Feature, WalletId};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_organisms::Offered;
use faraday_testkit::{VAULT_PASSPHRASE, kits, test_seeds, test_vault};

use crate::{Msg, Out, Press, State, Wallets};

/// One open vault with a key record, as the vault owner read it.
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

/// The Savings wallet with its first key loaded, short of a key, and an open vault that keeps a
/// record of its second key's fingerprint: the wallet's own key (`own`) with its passphrase, or a
/// seed kept with no passphrase that no wallet is known to use. The view, its vault, the
/// fingerprint and the wallet.
fn shelved(own: bool) -> (TestView, VaultId, Fingerprint, WalletId) {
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
    let file = test_vault().expect("the test vault");
    let Ok((vault, _)) = store.unlock(test_compute(), file, VAULT_PASSPHRASE) else {
        panic!("the vault opens")
    };
    let read = VaultKeys {
        vault,
        version: store.version(vault),
        name: faraday_port::Text::of("Vault"),
        keys: vec![VaultKey {
            record: 0,
            fingerprint: fp,
            no_passphrase: !own,
        }],
        wallet_keys: if own { vec![(0, wallet)] } else { Vec::new() },
    };
    let tv = tv().with_vaults(Box::new(Shelf(store, vec![read])));
    (tv, vault, fp, wallet)
}

/// The press offered on the lines of the chart's node of key `key`, with the line's text.
fn offered(state: &State, tv: &TestView, key: usize) -> Vec<(String, Press)> {
    use faraday_organisms::content::{Block, Organism};
    use faraday_templates::menu_page::Body;
    let cx = tv.ctx();
    faraday_app_test::with_show(|show| {
        let page = crate::page(
            state,
            crate::Page::Wallets,
            crate::Ways::default(),
            &cx.view,
            show,
        );
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        let Some(Block::Part(Organism::Chart(chart))) = content.0.last() else {
            panic!("the card ends with its chart");
        };
        chart.rows[1][key]
            .lines
            .iter()
            .filter_map(|l| match &l.press {
                Some(Offered::Yes(p)) => Some((l.text.as_str().to_owned(), p.clone())),
                _ => None,
            })
            .collect()
    })
}

fn shown(tv: &TestView, wallet: WalletId) -> State {
    let cx = tv.ctx();
    let mut state = State::new();
    let policy = &cx.view.session.wallets()[0].policy;
    state.came(wallet, policy, cx.view.session.keys(), test_compute());
    state.show_wallet(wallet);
    state
}

/// Invariant: A wallet short of a key that an open vault keeps as the wallet's own offers Load from vault on that key's node, and its press asks the session for that record, for the wallet.
/// Regression: The chart offered no way to load a key the open vault kept, so a wallet short of it stayed short from its own page.
/// Owner: app
#[test]
fn a_short_wallets_key_kept_in_a_vault_loads_from_its_node() {
    let (tv, vault, fp, wallet) = shelved(true);
    let mut state = shown(&tv, wallet);
    let load = Press::LoadFromVault { wallet, key: fp };
    let lines = offered(&state, &tv, 1);
    assert!(
        lines.iter().any(|(_, p)| *p == load),
        "Load from vault is offered"
    );
    let fx = seen(Wallets::update(&mut state, Msg::Press(load), &tv.ctx()));
    let asked = fx.changes.into_iter().next().expect("a change");
    let AnyChange::Session(Change::LoadVaultKey(LoadVaultKey {
        vault: from,
        fingerprint,
        wallet: of,
        ..
    })) = faraday_app_test::changed(asked).0
    else {
        panic!("the session is asked for the key")
    };
    assert_eq!((from, fingerprint, of), (vault, fp, Some(wallet)));
}

/// Invariant: A key not held, where an open vault keeps a seed with no passphrase that is not the wallet's own key, offers Load with a passphrase, whose press opens the vaults' sheet of those seeds for the wallet.
/// Regression: The sheet of seeds kept with no passphrase opened only from Spend's keys, never from the wallet's chart.
/// Owner: app
#[test]
fn a_seed_kept_with_no_passphrase_is_offered_on_the_chart() {
    let (tv, _, _, wallet) = shelved(false);
    let mut state = shown(&tv, wallet);
    let lines = offered(&state, &tv, 1);
    assert!(
        lines.iter().any(|(_, p)| *p == Press::VaultSeeds(wallet)),
        "Load with a passphrase is offered"
    );
    assert!(
        !lines
            .iter()
            .any(|(_, p)| matches!(p, Press::LoadFromVault { .. }))
    );
    let fx = seen(Wallets::update(
        &mut state,
        Msg::Press(Press::VaultSeeds(wallet)),
        &tv.ctx(),
    ));
    assert!(matches!(fx.outs.as_slice(), [Out::VaultSeeds(w)] if *w == wallet));
}
