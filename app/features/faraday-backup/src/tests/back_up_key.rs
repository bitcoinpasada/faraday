//! **Back up this key** on a key's details opens the backup of the wallet picked for the key on
//! that key's own item (`docs/WALLETS.md` §13).

use faraday_app_test::{TestView, seen};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Carried, Ctx, StepFlow, WalletId};
use faraday_plan::Item;

use super::{begun, held, items, on};
use crate::state::Stage;
use crate::{BackUp, Out, Own, Page, Step};

/// The fingerprint of test seed `n`.
fn key(cx: &Ctx<'_>, n: usize) -> Fingerprint {
    let key = cx.view.session.keys().all().nth(n);
    key.expect("the test seed is loaded").fingerprint
}

/// **Back up this key** for test seed `n` on the test wallet.
fn back_up(flow: &mut BackUp, cx: &Ctx<'_>, n: usize) -> Vec<Out> {
    let own = Own::BeginKey {
        wallet: WalletId::minted(0),
        key: key(cx, n),
    };
    assert!(flow.refuses(&own, &cx.view).is_none());
    seen(flow.own(own, cx)).outs
}

/// Invariant: Back up this key on a wallet of several keys opens the backup under way as it stands, on that key's copy item, where every item before it is done; an item before it not done stays before it, and opening ticks nothing. With no backup under way the wallet's backup begins on its plan.
/// Regression: Back up this key began the wallet's backup anew, so the copies already checked were to do again, or it opened the first item of the checklist, another key's, or marked the item it opened as done.
/// Owner: app
#[test]
fn back_up_this_key_opens_that_keys_item_and_ticks_nothing() {
    let view = TestView::device();
    let held = held("Savings", true, 0);
    let cx = on(&view, &held);

    let (mut fresh, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), &cx);
    let outs = back_up(&mut fresh, &cx, 1);
    assert!(matches!(
        outs.as_slice(),
        [Out::Open(Page::Backup), Out::Begun { .. }]
    ));
    assert_eq!(fresh.stage(), Stage::Plan);

    let mut flow = begun(&cx);
    assert!(flow.forward(&cx).is_ok());
    let ticked = |flow: &BackUp| -> Vec<Item> {
        let done = flow.rows().iter().filter(|r| r.done);
        done.map(|r| r.item).collect()
    };
    // The templates are to do first: the key's item does not open past them.
    let _ = back_up(&mut flow, &cx, 1);
    assert_ne!(flow.at(), Step::Item(Item::Copy(1)));
    assert!(ticked(&flow).is_empty());

    let _ = flow.own(Own::Next(Item::Templates), &cx);
    let _ = flow.own(Own::Copied { seed: 0 }, &cx);
    let was = ticked(&flow);
    assert_eq!(was, [Item::Templates, Item::Copy(0)]);
    let list = items(&flow);
    let outs = back_up(&mut flow, &cx, 1);
    assert!(matches!(outs.as_slice(), [Out::Open(Page::Backup)]));
    assert_eq!(flow.at(), Step::Item(Item::Copy(1)));
    assert_eq!(ticked(&flow), was, "nothing is ticked and nothing undone");
    assert_eq!(items(&flow), list);
}
