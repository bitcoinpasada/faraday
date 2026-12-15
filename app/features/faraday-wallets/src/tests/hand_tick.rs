//! A key's tick toggled by hand on a wallet's card, handed to the vaults to set or clear in every
//! open vault keeping the wallet (03 §7, `main`'s `vault_toggle_tick`).

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::Change;
use faraday_kernel::{AnyChange, Feature, WalletId};

use super::{demo_with, savings_policy, state_with};
use crate::{Msg, Press, State, Wallets};

/// Key `key` of wallet `id` pressed on the card: the key, and whether to set or clear it, each
/// change the press hands the vaults.
fn pressed(state: &mut State, view: &TestView, id: WalletId, key: u8) -> Vec<(usize, bool)> {
    let cx = view.ctx();
    let fx = seen(Wallets::update(
        state,
        Msg::Press(Press::Tick { wallet: id, key }),
        &cx,
    ));
    fx.changes
        .into_iter()
        .map(|c| {
            let (change, _) = faraday_app_test::changed(c);
            let AnyChange::Vaults(Change::SetTick(set)) = change else {
                panic!("the vaults set the tick");
            };
            assert_eq!(set.policy.same_text(), savings_policy().same_text());
            (set.key, set.on)
        })
        .collect()
}

/// Invariant: a key's tick pressed on the card is handed to the vaults as set, and pressed again as cleared, so a vault keeps the tick the card shows.
/// Regression: the tick lived only in the session, so a lock lost it; or only a tick was written and never its untick, so a vault kept vouching for a key the person had unticked.
/// Owner: app
#[test]
fn a_tick_pressed_on_the_card_is_set_then_cleared_in_the_vaults() {
    let view = demo_with(&[0]);
    let id = WalletId::minted(1);
    let mut state = state_with(&view, id);
    assert_eq!(pressed(&mut state, &view, id, 1), [(1, true)]);
    assert_eq!(pressed(&mut state, &view, id, 2), [(2, true)]);
    assert_eq!(pressed(&mut state, &view, id, 1), [(1, false)]);
}

/// Invariant: a press on a key a loaded key gives, on a place the wallet has no key at, or for a wallet no longer held hands the vaults nothing.
/// Regression: a press the card did not take still wrote a tick into the vaults, so a vault vouched for a key the card did not show as checked.
/// Owner: app
#[test]
fn a_tick_the_card_does_not_take_hands_the_vaults_nothing() {
    let view = demo_with(&[0]);
    let id = WalletId::minted(1);
    let mut state = state_with(&view, id);
    // Key 0 is the loaded key's own: not the person's to tick.
    assert!(pressed(&mut state, &view, id, 0).is_empty());
    assert!(pressed(&mut state, &view, id, 7).is_empty());
    state.gone(id);
    assert!(pressed(&mut state, &view, id, 1).is_empty());
}
