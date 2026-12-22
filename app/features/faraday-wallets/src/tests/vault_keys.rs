//! A key node of the chart offers the key an open vault keeps (`main`'s chart key node's way in):
//! Load from vault for the wallet's own key while it is short, else Load with a passphrase where an
//! open vault keeps a seed with none.

use faraday_app_test::{TestView, changed};
use faraday_kernel::AnyChange;
use faraday_kernel::session::{Change, LoadVaultKey};
use faraday_kernel::vaults::{VaultKey, VaultKeys};
use std::rc::Rc;

use super::{Shelf, came, id, offered, on_the_card, press, savings_policy, savings_with};
use crate::{Out, Press};

/// The Savings wallet with the keys of the first `loaded` seeds of 0 and 2, and an open vault that
/// keeps a record of its second key's fingerprint: the wallet's own key (`own`), or a seed kept
/// with no passphrase that no wallet is known to use. For one of its keys loaded, which leaves it
/// short, and for two, with the ways in its second key's node offers; both read one opened vault,
/// whose opening takes most of the time.
fn offers(own: bool) -> [(TestView, Vec<Press>); 2] {
    let (open, vault) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let fp = savings_policy().keys()[1].fingerprint().expect("an origin");
    let read = VaultKeys {
        vault,
        version: open.version(vault),
        name: faraday_port::Text::of("Vault"),
        keys: vec![VaultKey {
            record: 0,
            fingerprint: fp,
            no_passphrase: !own,
        }],
        wallet_keys: if own { vec![(0, id())] } else { Vec::new() },
    };
    let open = Rc::new(open);
    [&[0][..], &[0, 2]].map(|loaded| {
        let shelf = Shelf {
            open: open.clone(),
            keys: vec![read.clone()],
            plan: None,
        };
        let view = savings_with(loaded).with_vaults(Box::new(shelf));
        let cx = view.ctx();
        let mut ways = on_the_card(&came(&cx), &cx, |_, chart, _| offered(&chart.rows[1][1]));
        ways.retain(|p| matches!(p, Press::LoadFromVault { .. } | Press::VaultSeeds(_)));
        (view, ways)
    })
}

/// Invariant: A wallet short of a key that an open vault keeps as the wallet's own offers Load from vault on that key's node, and its press asks the session for that record, for the wallet; a wallet that can spend without it does not.
/// Regression: The chart offered no way to load a key the open vault kept, so a wallet short of it stayed short from its own page.
/// Owner: app
#[test]
fn a_short_wallets_key_kept_in_a_vault_loads_from_its_node() {
    let [(short, ways), (_, enough)] = offers(true);
    assert!(enough.is_empty());
    let [Press::LoadFromVault { wallet, key }] = ways.as_slice() else {
        panic!("Load from vault alone is offered")
    };
    let cx = short.ctx();
    let mut fx = press(&mut came(&cx), &cx, ways[0].clone());
    let AnyChange::Session(Change::LoadVaultKey(LoadVaultKey {
        vault,
        record: 0,
        fingerprint,
        wallet: Some(asked_for),
    })) = changed(fx.changes.pop().expect("a change")).0
    else {
        panic!("the session is asked for the key")
    };
    assert_eq!(Some(vault), cx.view.vaults.open().ids().next());
    assert_eq!((fingerprint, asked_for, *wallet), (*key, id(), id()));
}

/// Invariant: A key not held, where an open vault keeps a seed with no passphrase that is not the wallet's own key, offers Load with a passphrase, whether or not the keys here are enough to sign (F362); its press opens the vaults' sheet of those seeds for the wallet.
/// Regression: The sheet of seeds kept with no passphrase opened only from Spend's keys, never from the wallet's chart, or only from the chart of a wallet short of a key.
/// Owner: app
#[test]
fn a_seed_kept_with_no_passphrase_is_offered_on_the_chart() {
    for (view, ways) in offers(false) {
        let keys = view.ctx().view.session.keys().all().count();
        assert!(ways == [Press::VaultSeeds(id())], "beside {keys} keys");
        let cx = view.ctx();
        let fx = press(&mut came(&cx), &cx, ways[0].clone());
        assert!(matches!(fx.outs.as_slice(), [Out::VaultSeeds(w)] if *w == id()));
    }
}
