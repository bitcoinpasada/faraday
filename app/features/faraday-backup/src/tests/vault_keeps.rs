//! What a vault item's Save into asks before a seed recorded as a BIP-85 child is saved.

#![cfg(test)]

use faraday_app_test::{changed, seen};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::vaults::{BackupSave, Change};
use faraday_kernel::{Ctx, StepFlow};
use faraday_plan::Item;
use faraday_vault::records::field;

use crate::board::{BoardPress, Ready};
use crate::tests::{checklist, mainnet_spending, on};
use crate::tests_codex32::vault_view;
use crate::{BackUp, KeepPress, Own};

/// Opens the item of the plan's vault `v` and presses Save into; with what it sends, if anything.
fn save_into(flow: &mut BackUp, v: usize, cx: &Ctx<'_>) -> Option<BackupSave> {
    let n = flow.index_of(Item::Vault(v)).expect("the vault's item");
    flow.set_open(Some(n));
    let fx = flow
        .forward(cx)
        .unwrap_or_else(|_| panic!("Save into goes"));
    sent(seen(fx).changes)
}

fn sent(changes: Vec<faraday_kernel::ChangeFor<crate::Msg>>) -> Option<BackupSave> {
    changes.into_iter().find_map(|c| match changed(c).0 {
        AnyChange::Vaults(Change::BackupSave(save)) => Some(*save),
        _ => None,
    })
}

/// Invariant: A vault item's Save into asks, before anything is sent, whether the record of a seed that is a BIP-85 child keeps its origin; Cancel sends nothing and asks again at the next press; Save sends the save without what was unticked, and the plan's other vault takes the same answer without a second question.
/// Regression: The origin always saved with the seed and the person never asked.
/// Owner: app
#[test]
fn save_into_asks_once_what_a_seeds_record_keeps() {
    let view = vault_view();
    let mut held = mainnet_spending("m/84'/0'/0'");
    held.held_key = held.keys.info(0).map(|k| k.fingerprint);
    let words = held.keys.info(0).and_then(|k| k.word_count);
    let of = faraday_vault::child::ChildOf {
        parent: [1; 4],
        language: 0,
        words: words.expect("a key of words"),
        index: 0,
    };
    assert!(held.keys.set_child_of(0, Some(of)));
    let cx = on(&view, &held);
    let mut flow = checklist(&cx);
    let plan = BoardPress::Plan(Ready::TwoVaults);
    let _ = flow.own(Own::ChangePlan, &cx);
    let _ = flow.own(Own::Board(plan), &cx);
    assert!(flow.forward(&cx).is_ok());

    assert!(save_into(&mut flow, 0, &cx).is_none(), "asked first");
    let cancelled = seen(flow.own(Own::Keep(KeepPress::Cancel), &cx));
    assert!(sent(cancelled.changes).is_none() && flow.keeping().is_none());

    assert!(save_into(&mut flow, 0, &cx).is_none(), "asked again");
    let _ = flow.own(Own::Keep(KeepPress::Tick(0, 0)), &cx);
    let save = sent(seen(flow.own(Own::Keep(KeepPress::Save), &cx)).changes).expect("the save");
    let fp = save.keys[0].1;
    assert_eq!(save.without, vec![(fp, field::KEY_CHILD)]);

    let _ = flow.own(Own::VaultSaved(Ok(())), &cx);
    let second = save_into(&mut flow, 1, &cx).expect("saved with no question");
    assert_eq!(second.without, vec![(fp, field::KEY_CHILD)]);
}
