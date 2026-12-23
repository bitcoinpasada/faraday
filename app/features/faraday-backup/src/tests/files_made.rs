//! The wallet's sheets of the checklist (`docs/WALLETS.md` §13): made by Public files into the
//! Outbox, and done while they are there.

use faraday_app_test::TestView;
use faraday_bip::keys::Network;
use faraday_kernel::{Ctx, WalletId};
use faraday_plan::Item;
use faraday_testkit::{kits, test_seeds};
use faraday_text::Text;

use super::{Pressing, Run, begun_run, go_on, is_done, press_bar, tell};
use crate::board::BoardPress;
use crate::{Out, Own, Press};

/// The name Public files puts the sheet in the Outbox under.
const SHEET: &str = "savings-backup.pdf";

/// The open sheets' Make: whether it asks for the shares, not the whole sheet.
fn made(state: &mut Run, cx: &Ctx<'_>) -> bool {
    match go_on(state, cx).outs.as_slice() {
        [Out::MakeFiles { split, .. }] => *split,
        _ => panic!("the sheets' Continue is their Make"),
    }
}

/// Public files' answer, once the sheets are made.
fn listed(state: &mut Run, cx: &Ctx<'_>) {
    let files = Own::FilesListed {
        wallet: WalletId::minted(0),
        item: Item::Sheets,
        names: vec![Text::of(SHEET)],
    };
    let _ = tell(state, cx, files);
}

/// Change the plan: the partial descriptions put in or taken out, and back to the checklist with
/// the sheets open.
fn split_the_other_way(state: &mut Run, cx: &Ctx<'_>) {
    let _ = press_bar(state, cx, Pressing::Own(Press::ChangePlan));
    let was = state.inner().answers().split;
    let partials = Pressing::Own(Press::Board(Box::new(BoardPress::Partials)));
    let _ = press_bar(state, cx, partials);
    assert_ne!(state.inner().answers().split, was);
    let _ = go_on(state, cx);
    let _ = tell(state, cx, Own::Open(Item::Sheets));
}

/// Invariant: The wallet's sheets are done while the files made for the plan as it stands are in the Outbox: with the plan changed from the whole sheet to shares, they are to make again, also where the change came while they were being made; changed back, they are done.
/// Regression: The item kept only the names of the files made, so a plan changed to shares read them done by the whole sheet, and its sticks were written without a share.
/// Owner: app
#[test]
fn a_sheet_made_for_another_plan_does_not_do_the_item() {
    let view = test_seeds()
        .into_iter()
        .fold(TestView::device_on(Network::Testnet), TestView::with_key)
        .with_loaded_wallet(kits()[0].clone())
        .with_outbox_named(SHEET);
    let cx = view.ctx();
    let mut state = begun_run(&cx);
    let _ = press_bar(
        &mut state,
        &cx,
        Pressing::Own(Press::Board(Box::new(BoardPress::Customize))),
    );
    let _ = go_on(&mut state, &cx);
    let _ = tell(&mut state, &cx, Own::Next(Item::Templates));
    for seed in 0..3 {
        let _ = tell(&mut state, &cx, Own::Copied { seed });
    }
    let _ = tell(&mut state, &cx, Own::Open(Item::Sheets));
    let first = made(&mut state, &cx);
    split_the_other_way(&mut state, &cx);
    listed(&mut state, &cx);
    assert!(
        !is_done(&state, Item::Sheets),
        "asked for by the plan before"
    );
    split_the_other_way(&mut state, &cx);
    assert!(is_done(&state, Item::Sheets), "the plan they were made for");
    split_the_other_way(&mut state, &cx);
    assert!(!is_done(&state, Item::Sheets), "made for the plan before");
    assert_eq!(made(&mut state, &cx), !first);
}
