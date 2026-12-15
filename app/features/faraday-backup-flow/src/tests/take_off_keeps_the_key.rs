//! The Sticks and vaults card once the key is made: no edit leaves it in no vault it was made in.

use faraday_app_test::{TestView, with_show};
use faraday_kernel::StepFlow;
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};

use crate::kind::{Kind, Step};
use crate::{BackupFlow, Own, Press};

/// Invariant: Taking the made key's only vault off its only stick is drawn refused and changes nothing; moving it to another stick is taken.
/// Regression: Take off left the made key in no vault, so the lock would wipe its only copy.
/// Owner: app
#[test]
fn take_off_is_refused_where_it_would_lose_the_made_key() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = BackupFlow::new(Kind::Gpg);
    let _ = f.own(Own::Vaults(true), &cx);
    f.made = true;
    f.made_in = vec![0];
    let _ = f.own(Own::Chip(0, Some(0)), &cx);
    let mut refused = false;
    with_show(|show| {
        for b in f.card(&cx.view, show).0 {
            if let Block::Buttons(bs) = b {
                refused |= bs.iter().any(|b| {
                    matches!(
                        b.offered,
                        Offered::Refused(FlowPress::Own(Press::TakeOff(0, 0)), _)
                    )
                });
            }
        }
    });
    assert!(refused, "Take off is drawn refused");
    let before = f.plan.clone();
    let _ = f.own(Own::TakeOff(0, 0), &cx);
    assert!(f.plan == before, "the made key keeps its vault");
    // The chip is still chosen: moving the vault to Stick 3 keeps the key in it.
    let _ = f.own(Own::PutOn(1, false), &cx);
    assert_eq!(f.plan.places, vec![vec![], vec![1, 0]]);
    assert_eq!(f.step, Step::Where);
}
