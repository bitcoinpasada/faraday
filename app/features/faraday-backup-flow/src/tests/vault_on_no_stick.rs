//! The Sticks and vaults card: a vault taken off its only stick waits on the list, and Continue
//! waits for it.

use faraday_app_test::TestView;
use faraday_kernel::{Onward, StepFlow};

use crate::kind::{Kind, Step};
use crate::{BackupFlow, Own, Refusal};

/// Invariant: A vault on no stick stays in the plan and holds Continue, refused with "Vault 2 is on no stick", until a stick holds it again.
/// Regression: A vault taken off every stick was dropped from the plan unasked, or the flow went on with a vault no stick would carry.
/// Owner: app
#[test]
fn continue_waits_for_a_vault_on_no_stick() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = BackupFlow::new(Kind::Gpg);
    let _ = f.own(Own::Vaults(true), &cx);
    assert_eq!(f.plan.places, vec![vec![0], vec![1]]);
    let _ = f.own(Own::Chip(1, Some(1)), &cx);
    let _ = f.own(Own::TakeOff(1, 1), &cx);
    assert_eq!(f.plan.vaults.len(), 2, "the vault stays in the plan");
    assert_eq!(f.plan.places, vec![vec![0], vec![]]);
    assert!(matches!(
        f.onward(&cx.view),
        Onward::Refused(Refusal::OnNoStick(1))
    ));
    assert!(matches!(f.forward(&cx), Err(Refusal::OnNoStick(1))));
    assert_eq!(f.step, Step::Where);
    // From the list onto Stick 3: the layout is whole again and Continue goes on.
    let _ = f.own(Own::Chip(1, None), &cx);
    let _ = f.own(Own::PutOn(1, false), &cx);
    assert_eq!(f.plan.places, vec![vec![0], vec![1]]);
    assert!(f.forward(&cx).is_ok());
    assert_eq!(f.step, Step::Sticks);
}
