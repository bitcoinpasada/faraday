//! A register sheet's ticks reach the Wallets feature through the wallets area: at once where it
//! holds the wallet, and once the wallet comes where the session added it first (spec 03's
//! wallets area).

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{WalletSource, WalletView};
use faraday_kernel::shared::{Changed, session as shared_session};
use faraday_kernel::{AtLock, Carried, Feature, Notice, WalletId};
use faraday_keys::Keys;
use faraday_text::Text;

use super::Held;
use crate::{Msg, State, Wallets};

/// The savings wallet's id.
fn id() -> WalletId {
    WalletId::minted(0)
}

/// The savings wallet of the test kit, its first seed loaded here; with `wallet`, the session
/// holds the wallet.
pub(super) fn savings(wallet: bool) -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    let seed = faraday_testkit::test_seeds()[0];
    assert!(keys.add_words(c, seed.words, seed.name, None).is_ok());
    let text = faraday_testkit::savings();
    let body = text.split('#').next().unwrap_or(&text);
    let policy = WalletPolicy::parse_any(c, body).expect("a wallet");
    let wallets = if wallet {
        vec![WalletView {
            id: id(),
            name: Text::of("Savings"),
            policy,
            source: WalletSource::Made,
            checked: true,
            network: Network::Testnet,
            ticks: Vec::new(),
        }]
    } else {
        Vec::new()
    };
    Held { keys, wallets }
}

/// The sheet's ticks: every key of the savings wallet compared.
fn registered() -> Msg {
    let held = savings(true);
    let from = held.wallets[0].policy.clone();
    let n = from.keys().len();
    Msg::Registered {
        wallet: id(),
        from: Box::new(from),
        ticks: vec![true; n],
    }
}

/// A shared notice about the session.
fn told(changed: shared_session::Changed) -> Changed {
    Changed::Session(changed)
}

/// Invariant: Ticks for a wallet the Wallets feature does not hold yet wait in the area and go to it as the wallet comes, where they are merged and handed to the vaults to keep; nothing is lost and nothing is sent before.
/// Regression: The area never sent `Msg::Ticked`, and ticks sent before the wallet reached the Wallets feature were refused as gone, so a registered wallet's keys stayed unchecked.
/// Owner: app
#[test]
fn ticks_wait_for_their_wallet_and_reach_it_as_it_comes() {
    let view = TestView::device();
    let before = savings(false);
    let mut cx = view.ctx();
    cx.view.session = &before;
    let mut state: State = Wallets::start(&mut Carried::empty(), &cx).0;
    let fx = seen(Wallets::update(&mut state, registered(), &cx));
    assert!(fx.thens.is_empty() && fx.refused.is_empty());
    assert_eq!(state.ticks.len(), 1);
    let after = savings(true);
    let mut cx = view.ctx();
    cx.view.session = &after;
    let came = told(shared_session::Changed::WalletCame(id()));
    let fx = seen(Wallets::notice(&mut state, &Notice::Shared(&came), &cx));
    assert_eq!(state.ticks.len(), 0);
    let mut sent: Vec<Msg> = fx
        .thens
        .into_iter()
        .filter(|m| {
            matches!(m, Msg::Wallets(faraday_wallets::Msg::Ticked { wallet, .. }) if *wallet == id())
        })
        .collect();
    assert_eq!(
        sent.len(),
        1,
        "the ticks go to the Wallets feature as the wallet comes"
    );
    let ticked = sent.remove(0);
    assert!(Wallets::refuses(&state, &ticked, &cx.view).is_none());
    let fx = seen(Wallets::update(&mut state, ticked, &cx));
    assert!(fx.refused.is_empty());
    assert_eq!(
        fx.changes.len(),
        2,
        "the merged ticks go to the vaults and to the session's wallet"
    );
}

/// Invariant: Ticks for a wallet the Wallets feature holds go to it at once.
/// Regression: Ticks held back for a wallet already held would wait for a `WalletCame` that never comes again.
/// Owner: app
#[test]
fn ticks_for_a_wallet_held_go_at_once() {
    let view = TestView::device();
    let held = savings(true);
    let mut cx = view.ctx();
    cx.view.session = &held;
    let mut state: State = Wallets::start(&mut Carried::empty(), &cx).0;
    let came = told(shared_session::Changed::WalletCame(id()));
    let _ = Wallets::notice(&mut state, &Notice::Shared(&came), &cx);
    let fx = seen(Wallets::update(&mut state, registered(), &cx));
    assert!(matches!(
        fx.thens.as_slice(),
        [Msg::Wallets(faraday_wallets::Msg::Ticked { .. })]
    ));
    assert_eq!(state.ticks.len(), 0);
}

/// Invariant: Ticks waiting for a wallet go when that wallet leaves, and a lock loses every tick waiting.
/// Regression: Ticks waiting for a wallet that left, or from before a lock, were merged into a wallet of the same id later.
/// Owner: app
#[test]
fn ticks_waiting_go_with_their_wallet_and_at_a_lock() {
    let view = TestView::device();
    let before = savings(false);
    let mut cx = view.ctx();
    cx.view.session = &before;
    let mut state: State = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(&mut state, registered(), &cx);
    let gone = told(shared_session::Changed::WalletGone(id()));
    let _ = Wallets::notice(&mut state, &Notice::Shared(&gone), &cx);
    assert_eq!(state.ticks.len(), 0);
    let _ = Wallets::update(&mut state, registered(), &cx);
    assert_eq!(state.ticks.len(), 1);
    state.at_lock();
    assert_eq!(state.ticks.len(), 0);
}
