//! Once the last stick is bound, Make a new vault opens by itself where making a vault is all there
//! is to do (`docs/BACKUP-FLOW.md` §4.3, `main`'s `flow_create_first`).

use faraday_app_test::{TestView, seen};
use faraday_kernel::{FlowMsg, StepFlow};
use faraday_text::Text;

use super::another_vault::bound;
use crate::kind::{Kind, Step};
use crate::{BackupFlow, Own};

/// The vault Continue on Bring in the sticks sends **Make {vault}** for: a backup of new vaults,
/// changed by `with`, every stick of it put off.
fn made_first(view: &TestView, with: impl FnOnce(&mut BackupFlow)) -> Option<usize> {
    let mut f = BackupFlow::new(Kind::SecureBoot);
    let cx = view.ctx();
    assert!(f.forward(&cx).is_ok(), "Where goes on");
    for s in 0..f.slots.len() {
        for press in [Own::AskLater(s), Own::PutOff] {
            let _ = f.own(press, &cx);
        }
    }
    with(&mut f);
    let Ok(fx) = f.forward(&cx) else {
        panic!("Bring in the sticks goes on")
    };
    assert_eq!(f.step, Step::Vaults);
    let sent = seen(fx).thens;
    assert!(sent.len() <= 1);
    sent.into_iter().next().map(|m| match m {
        FlowMsg::Own(Own::Create(v)) => v,
        _ => panic!("Make a vault is all it sends"),
    })
}

/// Invariant: Continue on Bring in the sticks presses Make for the plan's first new vault where every vault is new and none is open; with a vault of the plan found on a stick, or any vault open, it presses nothing.
/// Regression: The Vaults card stood with nothing to do but Make {vault}; or, pressed for always, Make a new vault opened over a vault the person has to unlock.
/// Owner: app
#[test]
fn the_first_new_vault_is_made_only_where_making_is_all_there_is() {
    let view = TestView::device();
    assert_eq!(made_first(&view, |_| ()), Some(0));
    let found = |f: &mut BackupFlow| {
        let last = f.plan.vaults.last_mut().expect("a vault");
        last.existing = true;
        last.file = Some(Text::of("mine.kdbx"));
        // Its stick was read: one that holds a vault cannot be put off.
        for slot in &mut f.slots {
            slot.bound = Some(bound("MINE"));
        }
    };
    assert_eq!(made_first(&view, found), None);
    let open = TestView::device().with_open_vaults(&["Other"]);
    assert_eq!(made_first(&open, |_| ()), None);
}
