//! **Back up this key** on a key's details: which wallet's backup opens (`docs/WALLETS.md` §13).

use faraday_app_test::TestView;
use faraday_bip::keys::Network;
use faraday_kernel::KeyId;
use faraday_testkit::{TestWallet, test_seeds};

use crate::flows::wallet_for_key;

/// The kit's wallet `name`.
fn kit(name: &str) -> TestWallet {
    let found = faraday_testkit::kits().into_iter().find(|k| k.name == name);
    found.expect("the kit's wallet")
}

/// The place in the session's list of the wallet picked for the key at `key`.
fn picked(view: &TestView, key: usize) -> Option<usize> {
    let mut cx = view.ctx();
    // The kit's wallets are on Testnet, and the mode with them.
    cx.view.mode.network = Network::Testnet;
    let id: KeyId = cx.view.session.key_ids()[key];
    let (wallet, fp) = wallet_for_key(id, &cx.view)?;
    let shown = cx.view.session.key(id).expect("the key");
    assert_eq!(fp, shown.fingerprint, "the key asked for is the one opened");
    let mut all = cx.view.session.wallets().iter();
    all.position(|w| w.id == wallet)
}

/// Invariant: Back up this key opens the wallet whose backup was left part way; with none, a single-key wallet the key's seed alone gives back; for a key held for its backup, the first wallet it is held by. A key no loaded wallet uses has none to open.
/// Regression: Back up this key began the first wallet's backup while another's was under way, so its checked copies were lost; or a single key was sent through the plan of the multisig loaded before its own wallet.
/// Owner: app
#[test]
fn back_up_this_key_opens_the_wallet_left_part_way_then_the_keys_own() {
    let view = || {
        TestView::device()
            .with_key(test_seeds()[0])
            .with_loaded_wallet(kit("Savings"))
            .with_loaded_wallet(kit("Spending"))
    };
    assert_eq!(picked(&view(), 0), Some(1), "its own single-key wallet");
    assert_eq!(picked(&view().with_held_key(), 0), Some(0), "held");
    let savings = {
        let v = view();
        let cx = v.ctx();
        cx.view.session.wallets()[0].id
    };
    let part_way = view().with_backups(|b| b.add_part_way(savings));
    assert_eq!(picked(&part_way, 0), Some(0), "the backup left part way");

    let other = TestView::device()
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kit("Spending"));
    assert_eq!(picked(&other, 0), None, "no wallet here uses the key");
}
