//! The Sticks and vaults card after a stick was written: the counts never take from it.

use faraday_app_test::TestView;
use faraday_kernel::StepFlow;
use faraday_text::Text;

use crate::kind::Kind;
use crate::{BackupFlow, Own};

/// Invariant: The Sticks count does not take away a stick that was written, and the Vaults count does not take away a vault a written stick holds or lay a written stick out again.
/// Regression: Lowering a count after a write dropped the stick or its vault from the plan, so the copy written was no longer counted.
/// Owner: app
#[test]
fn the_counts_never_take_from_a_written_stick() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = BackupFlow::new(Kind::Gpg);
    let _ = f.own(Own::Vaults(true), &cx);
    assert_eq!(f.plan.places, vec![vec![0], vec![1]]);
    let k = f.slots.len() - 1;
    f.slots[k].written = Some(crate::Written {
        stick: Text::of("id"),
        label: Text::of("USB2"),
        serial: None,
        time: None,
        files: Vec::new(),
    });
    let before = f.plan.clone();
    let _ = f.own(Own::Sticks(false), &cx);
    assert!(f.plan == before, "the written stick stays");
    let _ = f.own(Own::Vaults(false), &cx);
    assert!(f.plan == before, "the written stick's vault stays");
    // One more stick keeps the written one as it is.
    let _ = f.own(Own::Sticks(true), &cx);
    assert_eq!(f.plan.places, vec![vec![0], vec![1], vec![1]]);
}
