//! A key made here whose passphrase only a vault keeps (`docs/BACKUP-FLOW.md` §10.2): held until its
//! stick is written, not let go with the last item before it.

use faraday_kernel::KeyId;
use faraday_kernel::session::WaitingItem;
use faraday_plan::{At, Item, Tag, What};

use super::handover::{in_vaults, planned_as, save_into, with, with_a_passphrase};
use super::{go_on, is_done, items, on, tell};
use crate::tests_plan::shelf_with;
use crate::{Out, Own};

/// Invariant: A key made here whose words are on paper and whose passphrase is alone in a vault is not let go once every item but Write to sticks is done.
/// Regression: Only a seed whole in a vault kept the hold, so the key went with its passphrase in an open vault alone, and a power off left it in no backup.
/// Owner: app
#[test]
fn a_key_whose_passphrase_only_a_vault_keeps_stays_held() {
    let mut held = with_a_passphrase();
    held.waiting = vec![WaitingItem::Held(KeyId::minted(0))];
    let view = with(shelf_with(Vec::new()));
    let cx = on(&view, &held);
    let mut answers = in_vaults(1);
    for spot in answers.map.iter_mut().flatten() {
        match spot.at {
            At::Vault(_) => spot.holds[0].0 = What::PassphraseSealed(0),
            _ => spot.holds.push((What::words(0), Tag::Secret)),
        }
    }
    let mut state = planned_as(&held, &answers);
    let mut said = Vec::new();
    for item in items(state.inner()) {
        let _ = tell(&mut state, &cx, Own::Open(item));
        match item {
            Item::Vault(v) => drop(save_into(&mut state, v, None, &cx)),
            Item::Copy(seed) => said.extend(tell(&mut state, &cx, Own::Copied { seed }).outs),
            Item::Sticks => {}
            _ => said.extend(tell(&mut state, &cx, Own::Next(item)).outs),
        }
    }
    let mut left = items(state.inner());
    left.retain(|i| !is_done(&state, *i));
    assert_eq!(left, [Item::Sticks]);
    said.extend(go_on(&mut state, &cx).outs);
    assert!(!said.iter().any(|o| matches!(o, Out::OnPaper(_))));
}
