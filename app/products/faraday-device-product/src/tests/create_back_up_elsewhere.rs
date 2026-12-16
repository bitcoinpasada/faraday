//! Back up begun on a wallet's own page while Make a new wallet still stands on its Check, by drawn
//! presses (`docs/WALLETS.md` §14).

use faraday_create::Press as C;
use faraday_present::Pressed as _;

use super::wallet_card::{act, card};
use super::{AppPress, Press, create_press, has, making_a_wallet_with_a_key, open_wallets};

/// Invariant: Check offers Change on the wallet just made; once Back up is begun on it from its own page, Make a new wallet opened again is on that Check and offers Change no more.
/// Regression: Change stayed offered, and took back a wallet whose key had already been written down: the key was in no wallet, and the one made again at another account was not the one backed up.
/// Owner: app
#[test]
fn change_is_not_offered_once_back_up_is_begun_on_the_wallets_page() {
    let mut run = making_a_wallet_with_a_key();
    run.rest();
    // Make the wallet.
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run.watch_text();
    let (change, descriptor) = (create_press(C::TakeBack), create_press(C::Descriptor));
    run.scroll_to(&change);
    assert!(has(&run, &change), "Check offers Change: {:?}", run.texts());

    open_wallets(&mut run);
    run.rest();
    run.touch_where(card(|c| matches!(c, faraday_wallets::Press::Open(_))));
    run.rest();
    run.touch_where(act(faraday_wallets::Act::BackUp));
    run.rest();

    run.touch(&Press::App(AppPress::Open(super::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    // Make a new wallet is the flow in progress there: its Resume row stands where Home's
    // Make a new wallet lead gave way to it.
    run.touch_where(|p| {
        p.kind() == "faraday-home.Make"
            || matches!(
                super::session_press(p),
                Some(faraday_present::SessionPress::Resume(
                    faraday_kernel::session::Going::Create
                ))
            )
    });
    run.rest();
    run.scroll_to(&descriptor);
    assert!(has(&run, &descriptor), "Check is up: {:?}", run.page());
    run.scroll_to(&change);
    assert!(!has(&run, &change), "Change is offered no more");
}
