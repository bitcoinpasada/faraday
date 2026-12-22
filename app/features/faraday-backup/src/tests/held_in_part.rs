//! A key made here whose passphrase only a vault keeps (`docs/BACKUP-FLOW.md` §10.2): held until its
//! stick is written, not let go with the last item before it.

use faraday_app_test::{TestView, seen};
use faraday_kernel::session::WaitingItem;
use faraday_kernel::{KeyId, StepFlow};
use faraday_plan::{At, Item, Tag, What};

use super::handover::{in_vaults, planned_as, save_into, with_a_passphrase};
use super::on;
use crate::tests_plan::shelf_with;
use crate::{Out, Own};

/// Invariant: A key made here whose words are on paper and whose passphrase is alone in a vault is not let go once every item but Write to sticks is done.
/// Regression: Only a seed whole in a vault kept the hold, so the key went with its passphrase in an open vault alone, and a power off left it in no backup.
/// Owner: app
#[test]
fn a_key_whose_passphrase_only_a_vault_keeps_stays_held() {
    let mut held = with_a_passphrase();
    held.waiting = vec![WaitingItem::Held(KeyId::minted(0))];
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf_with(Vec::new())));
    let cx = on(&view, &held);
    let mut answers = in_vaults(1);
    for spot in answers.map.iter_mut().flatten() {
        match spot.at {
            At::Vault(_) => spot.holds[0].0 = What::PassphraseSealed(0),
            _ => spot.holds.push((What::words(0), Tag::Secret)),
        }
    }
    let mut flow = planned_as(&held, &answers);
    let mut said = Vec::new();
    for _ in 0..12 {
        let next = flow.rows().iter().find(|r| !r.done).map(|r| r.item);
        let Some(item) = next.filter(|i| *i != Item::Sticks) else {
            break;
        };
        let _ = flow.own(Own::Open(item), &cx);
        match item {
            Item::Vault(v) => drop(save_into(&mut flow, v, None, &cx)),
            Item::Copy(seed) => said.extend(seen(flow.own(Own::Copied { seed }, &cx)).outs),
            _ => said.extend(seen(flow.own(Own::Next(item), &cx)).outs),
        }
    }
    let left: Vec<Item> = flow
        .rows()
        .iter()
        .filter(|r| !r.done)
        .map(|r| r.item)
        .collect();
    assert_eq!(left, [Item::Sticks]);
    let gone = said.iter().any(|o| matches!(o, Out::OnPaper(_)));
    assert!(!gone && flow.paper_only_done().is_empty());
}
