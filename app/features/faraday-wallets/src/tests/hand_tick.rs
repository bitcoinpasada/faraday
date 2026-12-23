//! A key's tick toggled by hand on a wallet's card, handed to the vaults to set or clear in every
//! open vault keeping the wallet (03 §7, `main`'s `vault_toggle_tick`).

use faraday_app_test::{TestView, changed};
use faraday_kernel::AnyChange;
use faraday_kernel::vaults::Change;

use super::{came, id, press, savings_policy, savings_with};
use crate::{Press, State};

/// Key `key` of the wallet pressed on the card: the key, and whether to set or clear it, each
/// change the press hands the vaults.
fn pressed(state: &mut State, view: &TestView, key: u8) -> Vec<(usize, bool)> {
    let fx = press(state, &view.ctx(), Press::Tick { wallet: id(), key });
    let changes = fx.changes.into_iter();
    changes
        .filter_map(|c| match changed(c).0 {
            AnyChange::Vaults(Change::SetTick(set)) => {
                assert_eq!(set.policy.same_text(), savings_policy().same_text());
                Some((set.key, set.on))
            }
            _ => None,
        })
        .collect()
}

/// Invariant: a key's tick pressed on the card is handed to the vaults as set, and pressed again as cleared, so a vault keeps the tick the card shows.
/// Regression: the tick lived only in the session, so a lock lost it; or only a tick was written and never its untick, so a vault kept vouching for a key the person had unticked.
/// Owner: app
#[test]
fn a_tick_pressed_on_the_card_is_set_then_cleared_in_the_vaults() {
    let view = savings_with(&[0]);
    let mut state = came(&view.ctx());
    assert_eq!(pressed(&mut state, &view, 1), [(1, true)]);
    assert_eq!(pressed(&mut state, &view, 2), [(2, true)]);
    assert_eq!(pressed(&mut state, &view, 1), [(1, false)]);
}

/// Invariant: a press on a key a loaded key gives, or on a place the wallet has no key at, hands the vaults nothing.
/// Regression: a press the card did not take still wrote a tick into the vaults, so a vault vouched for a key the card did not show as checked.
/// Owner: app
#[test]
fn a_tick_the_card_does_not_take_hands_the_vaults_nothing() {
    let view = savings_with(&[0]);
    let mut state = came(&view.ctx());
    // Key 0 is the loaded key's own: not the person's to tick.
    assert!(pressed(&mut state, &view, 0).is_empty());
    assert!(pressed(&mut state, &view, 7).is_empty());
}
