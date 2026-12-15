//! Decode's Transaction step takes the held transactions from the pick inside Your choices alone:
//! with none held the pick says so, and the card keeps only the ways in.

use faraday_app_test::TestView;
use faraday_kernel::Feature;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};

use crate::{Decode, DecodePress};

/// Invariant: With no transaction in Files the Transaction step's pick says that none waits, and the card holds no list of its own, only Type it, Scan and Open Files, each drawn pressable on a wide window and on the small panel.
/// Regression: The empty Files is a list the Transaction card builds by hand, its line and its ways beside the pick that lists the held transactions.
/// Owner: app
#[test]
fn with_no_transaction_held_the_pick_says_so_and_the_card_keeps_the_ways() {
    let strings = &faraday_strings::EN;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let state = Decode::start(&mut faraday_kernel::Carried::empty(), &cx).0;
    let lists = view.showing(|v, s| {
        ShowFlow::card(state.flow(), v, s)
            .0
            .iter()
            .filter(|b| matches!(b, Block::List { .. }))
            .count()
    });
    assert_eq!(lists, 0, "the card keeps no list of Files");
    for size in [(1600, 1100), (480, 640)] {
        let (texts, presses) = view.showing(|v, s| {
            let model = <Decode as faraday_present::Present>::present(&state, v, s);
            let texts = faraday_app_test::texts_of(size, |ui| {
                <Decode as faraday_present::Page>::draw(&model, ui);
            });
            let presses: Vec<DecodePress> = faraday_app_test::hits_of(size, |ui| {
                <Decode as faraday_present::Page>::draw(&model, ui);
            })
            .into_iter()
            .filter_map(|h| match h.press {
                FlowPress::Own(p) => Some(p),
                _ => None,
            })
            .collect();
            (texts, presses)
        });
        assert!(
            texts
                .iter()
                .any(|t| t.contains(strings.decode_no_transaction_waits)),
            "{size:?}: {texts:?}"
        );
        for way in [DecodePress::TypeIt, DecodePress::Scan, DecodePress::Files] {
            assert!(presses.contains(&way), "{size:?}: a way in is drawn");
        }
    }
}
