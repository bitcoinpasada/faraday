//! A key the plan keeps only on paper is released once every item of its checklist is done
//! (`docs/BACKUP-FLOW.md` §10.2), and not before.

use faraday_app_test::TestView;
use faraday_kernel::KeyId;
use faraday_kernel::session::WaitingItem;
use faraday_plan::Item;

use super::{Seen, go_on, held, items, on, planned_run, tell};
use crate::{Out, Own};

/// The keys the effects say are kept on paper, for the wallets area to release.
fn released(fx: Seen) -> Vec<KeyId> {
    let outs = fx.outs.into_iter();
    outs.filter_map(|o| match o {
        Out::OnPaper(k) => Some(k),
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
    // A plan of paper alone: the templates, the copy and the envelopes; no stick to write.
    let mut state = planned_run(&held, |a| a.wallet = [false; 4]);
    let _ = go_on(&mut state, &cx);
    assert_eq!(
        items(state.inner()),
        [Item::Templates, Item::Copy(0), Item::Envelopes]
    );
    for own in [Own::Next(Item::Templates), Own::Copied { seed: 0 }] {
        assert!(released(tell(&mut state, &cx, own)).is_empty());
    }
    assert!(released(go_on(&mut state, &cx)).is_empty());
    let last = Own::Next(Item::Envelopes);
    assert_eq!(released(tell(&mut state, &cx, last)), [KeyId::minted(0)]);
}
