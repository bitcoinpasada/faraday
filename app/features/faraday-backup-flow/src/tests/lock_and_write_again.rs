//! Back up's Lock and write for a wallet that has a backup here already (`docs/BACKUP-FLOW.md`
//! §15.8).

use faraday_app_test::{TestView, seen};
use faraday_kernel::StepFlow;
use faraday_plan::Tag;

use super::plan_after_lock::past_the_lock;
use super::public_files_own_stick::handed;
use crate::kind::{Kind, Step};
use crate::{BackupFlow, Out, Own};

/// Hands the wallet's checklist over again, and says whether the lock was asked.
fn again(f: &mut BackupFlow) -> bool {
    let v = TestView::device();
    let files: Vec<(faraday_plan::What, Tag)> = Vec::new();
    let fx = seen(f.own(Own::Wallet(Box::new(handed(files))), &v.ctx()));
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
