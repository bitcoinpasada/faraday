//! Back up's Lock and write for a wallet that has a backup here already (`docs/BACKUP-FLOW.md`
//! §15.8).

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::session::{self, Change};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{FlowMsg, StepFlow};
use faraday_plan::Tag;

use super::plan_after_lock::past_the_lock;
use super::public_files_own_stick::handed;
use crate::kind::{Kind, Step};
use crate::{BackupFlow, Out, Own};

/// Hands the wallet's checklist over again, and says whether the lock was asked: once the session
/// has answered that the wallet's holds are this flow's, and not before.
fn again(f: &mut BackupFlow) -> bool {
    let v = TestView::device();
    let files: Vec<(faraday_plan::What, Tag)> = Vec::new();
    let mut fx = seen(f.own(Own::Wallet(Box::new(handed(files))), &v.ctx()));
    if !fx.changes.is_empty() {
        assert!(fx.outs.is_empty(), "no lock before the holds have moved");
        let (change, reply) = changed(fx.changes.remove(0));
        assert!(matches!(change, AnyChange::Session(Change::HoldToFlow(_))));
        let (msg, _) = reply(Done::Session(session::Done::HoldToFlow(())));
        let FlowMsg::Own(own) = msg else {
            panic!("the flow's own message");
        };
        fx = seen(f.own(own, &v.ctx()));
    }
    let locks = matches!(fx.outs.as_slice(), [Out::LockAndWrite]);
    let said = fx.notes.len() == 1;
    assert!(locks != said, "it locks, or says why it does not");
    locks
}

/// Invariant: Lock and write on a wallet whose backup is past its lock takes nothing: the backup keeps its plan and its step, shown or beside another flow, no lock is asked and the person is told; once that backup is done, Lock and write begins the wallet's next one.
/// Regression: The second checklist replaced the plan whose sticks were being written, so the sticks written were of no plan.
/// Owner: app
#[test]
fn lock_and_write_leaves_a_backup_past_its_lock_as_it_is() {
    let mut f = past_the_lock(|_| ());
    let (plan, slots) = (f.plan.clone(), f.slots.clone());
    assert!(!again(&mut f));
    assert!(f.plan == plan && f.slots == slots);
    assert_eq!(f.step, Step::Write);

    let mut shown = BackupFlow::new(Kind::Gpg);
    shown.beside = vec![f];
    assert!(!again(&mut shown));
    assert!(shown.kind == Kind::Gpg && shown.beside[0].plan == plan);

    shown.beside[0].step = Step::Done;
    assert!(again(&mut shown));
    assert!(shown.kind.is_wallet() && shown.step == Step::Lock);
    assert!(shown.plan != plan, "the new checklist's plan");
    assert!(shown.beside.is_empty(), "the backup that was done is gone");
}

/// Invariant: Lock and write after a vault was added past the lock has the session give this flow the holds of the wallet's keys again, a key released already among them, before it asks the lock.
/// Regression: The lock was asked at once, so a vault added with an old mark on the key was sealed as waiting for the backup that wrote it, and a key restored from it signed nothing.
/// Owner: app
#[test]
fn the_lock_of_a_round_takes_the_holds_first() {
    let view = TestView::device()
        .with_key(faraday_testkit::test_seeds()[0])
        .with_key(faraday_testkit::test_seeds()[1]);
    let cx = view.ctx();
    let ids = cx.view.session.key_ids();
    let key = cx.view.session.key(ids[0]).expect("the key").fingerprint;
    let mut f = past_the_lock(|h| h.held = vec![key]);
    f.step = Step::Lock;
    f.live.open = None;
    let mut fx = seen(f.forward(&cx).unwrap_or_else(|_| panic!("it is taken")));
    assert!(fx.outs.is_empty(), "no lock before the holds have moved");
    let (change, reply) = changed(fx.changes.remove(0));
    assert!(matches!(
        change,
        AnyChange::Session(Change::HoldToFlow(session::HoldToFlow(k))) if k == [ids[0]]
    ));
    let FlowMsg::Own(own) = reply(Done::Session(session::Done::HoldToFlow(()))).0 else {
        panic!("the flow's own message");
    };
    let fx = seen(f.own(own, &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::LockAndWrite]));
}
