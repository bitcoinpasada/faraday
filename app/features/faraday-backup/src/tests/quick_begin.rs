//! A single key backed up as words, begun from Make a new wallet, Restore or Back up this key, opens on the quick
//! paper backup's Make a copy (`docs/BACKUP-FLOW.md` §19.1, §19.2).

use faraday_app_test::TestView;
use faraday_kernel::StepFlow;
use faraday_plan::Item;
use faraday_strings::EN;

use super::quick_support::{begun_quick, title};
use super::{Pressing, drawn, held, on};
use crate::state::Stage;
use crate::{From, Out, Step};

/// Invariant: Begun from Make a new wallet, Restore or a key's Back up this key, a single key whose seed alone gives the wallet back opens on Make a copy over Paper only's checklist of the words alone, with no checklist or board drawn and I wrote them down at its foot; begun from a wallet's page it opens on the plan's board.
/// Regression: The quick paper backup was not built, so a new single-key wallet opened on the board's plan and its checklist, the path the spec keeps for the plans that need it.
/// Owner: app
#[test]
fn a_single_key_from_create_or_restore_opens_on_make_a_copy() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let key = held.keys_ref().all().next().expect("a key").fingerprint;
    for from in [From::Create, From::Restore, From::Key(key)] {
        let (state, fx) = begun_quick(&cx, from);
        assert!(matches!(
            fx.outs.as_slice(),
            [Out::Open(crate::Page::Backup), Out::Begun { .. }]
        ));
        let flow = state.inner();
        assert_eq!(flow.stage(), Stage::Checklist);
        assert_eq!(flow.at(), Step::Item(Item::Copy(0)));
        let items: Vec<Item> = flow.rows().iter().map(|r| r.item).collect();
        assert_eq!(items, [Item::Templates, Item::Copy(0), Item::Envelopes]);
        assert_eq!(title(&state), Some(EN.quick_write_title));
        let (texts, hits) = drawn(&state, &cx, false);
        assert!(texts.iter().any(|t| t == EN.quick_wrote_them));
        assert!(texts.iter().any(|t| t == EN.quick_more_ways));
        assert!(!texts.iter().any(|t| t == EN.backup_change_the_plan));
        assert!(hits.contains(&Pressing::continue_hit()));
    }
    let (state, _) = begun_quick(&cx, From::Wallet);
    assert_eq!(state.inner().stage(), Stage::Plan);
    assert_ne!(title(&state), Some(EN.quick_write_title));
}
