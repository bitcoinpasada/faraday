//! A key the plan keeps only on paper is released once every item of its checklist is done
//! (`docs/BACKUP-FLOW.md` §10.2), and not before.

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::session::{self, WaitingItem};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{FlowFx, KeyId, StepFlow};
use faraday_plan::Item;

use super::{begun, held, items, on};
use crate::{BackUp, Own};

/// The keys the effects release.
fn released(fx: FlowFx<BackUp>) -> Vec<KeyId> {
    seen(fx)
        .changes
        .into_iter()
        .filter_map(|c| match changed(c).0 {
            AnyChange::Session(session::Change::Release(session::Release(k))) => Some(k),
            _ => None,
        })
        .collect()
}

/// Invariant: A wallet whose plan keeps its key only on paper releases the key the session holds for its backup when the last item of the checklist is done, once, and releases nothing while an item is left.
/// Regression: Nothing sent the release for a key kept only on paper, so the key made for the wallet stayed held until power-off and nothing could be received or signed with it after a whole backup.
/// Owner: app
#[test]
fn a_key_kept_only_on_paper_is_released_when_the_last_item_is_done() {
    let view = TestView::device();
    let mut held = held("Spending", true, 0).with_first_key();
    held.waiting = vec![WaitingItem::Held(KeyId::minted(0))];
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    // A plan of paper alone: the templates, the copy and the envelopes; no stick to write.
    let mut answers = flow.answers().clone();
    answers.wallet = [false; 4];
    flow.set_answers(answers, &cx);
    assert!(flow.forward(&cx).is_ok());
    assert_eq!(
        items(&flow),
        [Item::Templates, Item::Copy(0), Item::Envelopes]
    );
    assert!(released(flow.own(Own::Next(Item::Templates), &cx)).is_empty());
    assert!(
        released(flow.own(Own::Copied { seed: 0 }, &cx)).is_empty(),
        "the envelopes are left: the key stays held"
    );
    let fx = flow.forward(&cx).expect("the envelopes open");
    assert!(released(fx).is_empty());
    assert_eq!(
        released(flow.own(Own::Next(Item::Envelopes), &cx)),
        vec![KeyId::minted(0)],
        "the last item done releases the key"
    );
}
