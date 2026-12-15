//! The Sticks and vaults card's two counts: each press lays the vaults out by the first rule,
//! and a count at its bound draws no press.

use faraday_app_test::{TestView, with_show};
use faraday_kernel::{StepFlow, View};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};

use crate::kind::{Kind, Step};
use crate::{BackupFlow, Own, Press};

/// A stepper's press as the card offers it.
type Offer = Offered<FlowPress<Step, Press>>;

/// The minus and plus of the card's steppers, Vaults first, as the card offers them.
fn steppers(f: &BackupFlow, view: &View<'_>) -> Vec<(Offer, Offer)> {
    let mut out = Vec::new();
    with_show(|show| {
        for b in f.card(view, show).0 {
            if let Block::Stepper(s) = b {
                out.push((s.minus, s.plus));
            }
        }
    });
    out
}

/// Invariant: Raising and lowering the counts lays the vaults out by the card's first rule: one vault a stick in order, the rest on the last stick, a copy of the last vault on each stick past them; several on one stick are kept together; one vault and one stick draw no minus.
/// Regression: A count changed the number but not the layout, or lowered below one vault or one stick.
/// Owner: app
#[test]
fn the_counts_lay_the_vaults_out_by_the_first_rule() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = BackupFlow::new(Kind::Gpg);
    assert_eq!(f.plan.places, vec![vec![0], vec![0]]);
    let _ = f.own(Own::Sticks(true), &cx);
    assert_eq!(f.plan.places, vec![vec![0], vec![0], vec![0]]);
    let _ = f.own(Own::Vaults(true), &cx);
    assert_eq!(f.plan.places, vec![vec![0], vec![1], vec![1]]);
    let _ = f.own(Own::Vaults(true), &cx);
    assert_eq!(f.plan.places, vec![vec![0], vec![1], vec![2]]);
    let _ = f.own(Own::Sticks(false), &cx);
    assert_eq!(f.plan.places, vec![vec![0], vec![1, 2]]);
    assert_eq!(f.plan.together, vec![1]);
    let _ = f.own(Own::Vaults(false), &cx);
    let _ = f.own(Own::Vaults(false), &cx);
    assert_eq!(f.plan.vaults.len(), 1);
    assert_eq!(f.plan.places, vec![vec![0], vec![0]]);
    let _ = f.own(Own::Sticks(false), &cx);
    assert_eq!(f.plan.places, vec![vec![0]]);
    // One vault and one stick: neither count goes lower, and neither minus is drawn live.
    let before = f.plan.clone();
    let _ = f.own(Own::Vaults(false), &cx);
    let _ = f.own(Own::Sticks(false), &cx);
    assert!(f.plan == before);
    for (minus, plus) in steppers(&f, &cx.view) {
        assert!(matches!(minus, Offered::No));
        assert!(matches!(plus, Offered::Yes(_)));
    }
    assert_eq!(f.step, Step::Where);
}
