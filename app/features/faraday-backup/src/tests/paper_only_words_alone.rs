//! The board's Paper only plan keeps the words alone only where the seed alone gives the wallet
//! back (`docs/BACKUP-FLOW.md` §19.1).

use faraday_app_test::TestView;
use faraday_kernel::StepFlow;
use faraday_plan::Item;

use super::{begun_run, go_on, items, mainnet_spending, on, tell};
use crate::board::{BoardPress, Ready};
use crate::{Own, Step};

/// The checklist Paper only makes for the single-key wallet at account path `path`.
fn paper_only_items(path: &str) -> Vec<Item> {
    let view = TestView::device();
    let held = mainnet_spending(path);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let plan = Own::Board(BoardPress::Plan(Ready::PaperOnly));
    let _ = tell(&mut state, &cx, plan);
    let _ = go_on(&mut state, &cx);
    assert_eq!(state.inner().at(), Step::Checklist);
    items(state.inner())
}

/// Invariant: Paper only on a single-key wallet whose seed alone gives it back keeps the words alone (no wallet sheet, no Write to sticks); on one whose seed alone does not (another account), its checklist keeps the wallet's sheet, so the wallet can be rebuilt from the paper.
/// Regression: Paper only kept the words alone for any single key, so a wallet at another account was backed up with nothing that says which account to rebuild (main 19de8802c).
/// Owner: app
#[test]
fn paper_only_keeps_the_sheet_where_the_seed_alone_does_not_give_the_wallet_back() {
    let standard = paper_only_items("m/84'/0'/0'");
    assert!(!standard.contains(&Item::Sheets), "{standard:?}");
    assert!(!standard.contains(&Item::Sticks), "{standard:?}");
    let other = paper_only_items("m/84'/0'/1'");
    assert!(other.contains(&Item::Sheets), "{other:?}");
}
