//! I destroyed it on a kept old SLIP-39 share, as Back up's paper section draws it
//! (`docs/BACKUP-FLOW.md` §17.26, F293).

use faraday_app_test::TestView;
use faraday_kernel::session::Read;
use faraday_kernel::{Carried, StepFlow, WalletId};
use faraday_strings::EN;
use faraday_vault::slip39::{Group, Slip39Facts};

use super::old_support::{destroyed, places_of, to_checklist};
use super::{drawn, held, on, press_drawn};
use crate::tests_plan::shelf;
use crate::{BackUp, From, Old, Own};

/// A one-group set of three shares, two of which recover it, under `identifier`.
fn set(identifier: u16) -> Slip39Facts {
    Slip39Facts {
        identifier,
        exponent: 0,
        threshold: 1,
        groups: vec![Group {
            threshold: 2,
            count: 3,
            made: 0b111,
        }],
    }
}

/// Invariant: A plan whose SLIP-39 set is not the key's keeps its placed shares as old shares, each drawn with I destroyed it; the old shares read as rebuilding the key while the group's threshold of them is kept, and a share destroyed leaves the plan.
/// Regression: The old shares were drawn with no way to say one was destroyed, so the plan went on counting a share burnt long ago toward rebuilding the key.
/// Owner: app
#[test]
fn a_destroyed_old_share_leaves_the_plan_and_the_rest_rebuild_while_enough_are_kept() {
    let mut held = held("Spending", true, 0);
    assert!(held.keys_mut().set_slip39(0, Some(set(100))));
    let policy = held
        .wallet(WalletId::minted(0))
        .expect("the wallet")
        .policy
        .clone();
    // The plan a vault saved while the key's set was the one with identifier 100, its shares
    // placed.
    let saved = {
        let view = TestView::device();
        let cx = on(&view, &held);
        let (mut flow, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), &cx);
        let _ = flow.own(
            Own::Begin {
                wallet: WalletId::minted(0),
                from: From::Wallet,
            },
            &cx,
        );
        flow.answers().clone()
    };
    // The key's set is another one now.
    assert!(held.keys_mut().set_slip39(0, None));
    assert!(held.keys_mut().set_slip39(0, Some(set(200))));
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf(&policy, &saved)));
    let cx = on(&view, &held);
    let mut state = to_checklist(&cx);
    let old: Vec<Old> = crate::old::kept(state.inner().answers())
        .into_iter()
        .map(|(o, _)| o)
        .collect();
    assert_eq!(old.len(), 3);
    assert!(old.iter().all(|o| matches!(o, Old::Share(0, 100, 0, _))));
    let rebuilds = |state: &super::Run| {
        drawn(state, &cx, false)
            .0
            .iter()
            .any(|t| t == EN.paper_old_shares_rebuild)
    };
    assert!(rebuilds(&state));
    // Two of three kept still rebuild it; one does not.
    let _ = press_drawn(&mut state, &cx, false, destroyed(old[0]));
    assert!(places_of(&state, old[0]).is_empty());
    assert!(rebuilds(&state));
    let _ = press_drawn(&mut state, &cx, false, destroyed(old[1]));
    assert!(places_of(&state, old[1]).is_empty());
    assert_eq!(places_of(&state, old[2]).len(), 1);
    assert!(!rebuilds(&state));
}
