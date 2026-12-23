//! Back up begun again on a wallet whose backup flow is past its lock: the flow answers with the
//! marks Back up handed it at Lock and write (`docs/BACKUP-FLOW.md` §10.2, §15.8).

use faraday_app_test::{TestView, seen};
use faraday_kernel::{StepFlow, WalletId};
use faraday_text::Text;

use crate::kept_tests::wallet_made;
use crate::kind::{Kind, Step};
use crate::sticks::Sealed;
use crate::tests::plan_after_lock::past_the_lock;
use crate::{BackupFlow, Out, Own};

/// Vault `vault` of the plan, sealed whole.
fn sealed(vault: usize) -> Sealed {
    Sealed {
        vault,
        name: Text::of("home.kdbx"),
        len: 1,
        sha: [1; 32],
    }
}

fn begun(f: &mut BackupFlow, checksum: &str) -> Vec<Out> {
    begun_on(f, checksum, "another")
}

fn begun_on(f: &mut BackupFlow, checksum: &str, same: &str) -> Vec<Out> {
    let view = TestView::device();
    seen(f.own(
        Own::BackUpBegun {
            wallet: WalletId::minted(3),
            checksum: Text::of(checksum),
            same: Text::of(same),
        },
        &view.ctx(),
    ))
    .outs
}

/// Invariant: Back up begun on a wallet whose flow (shown or beside the one shown) is past its lock gets that flow's marks back, for that wallet; a flow of another wallet, or one written to the end, answers nothing, and the flow's step does not move.
/// Regression: The marks the flow carried across the lock were read by no one, so Back up begun after the lock asked again for every item done before Lock and write.
/// Owner: app
#[test]
fn the_flow_past_its_lock_gives_back_its_marks() {
    let mut f = wallet_made();
    f.sealing = [0, 1].map(sealed).into();
    let marks = f.wallet.as_ref().map(|w| w.marks.clone());
    assert!(matches!(
        begun(&mut f, "qwer1234").as_slice(),
        [Out::MarksKept { wallet, marks: m }, Out::PlanNow(_)]
            if *wallet == WalletId::minted(3) && Some(&**m) == marks.as_ref()
    ));
    assert_eq!(f.step, Step::Write);
    assert!(begun(&mut f, "zxcv5678").is_empty());
    // Beside a flow of another kind shown, it answers the same.
    let mut shown = BackupFlow::new(Kind::Gpg);
    shown.beside = vec![wallet_made()];
    assert!(matches!(
        begun(&mut shown, "qwer1234").as_slice(),
        [Out::MarksKept { .. }, Out::PlanNow(_)]
    ));
    // Written to the end, it is past nothing.
    let mut done = wallet_made();
    done.step = Step::Done;
    assert!(begun(&mut done, "qwer1234").is_empty());
}

/// Invariant: A wallet loaded with its keys written in another order is the one the backup past its lock is of: Back up is told so, without the marks and the plan, which go by the order of the keys.
/// Regression: Its checksum is another, so Back up made a new checklist and saved a new plan over the one the backup is written by.
/// Owner: app
#[test]
fn a_wallet_in_another_order_of_its_keys_is_past_its_lock_too() {
    let mut f = past_the_lock(|h| h.marks.printed = true);
    let same = "ab".repeat(16);
    let marks = |outs: Vec<Out>| match outs.as_slice() {
        [Out::MarksKept { marks, .. }] => Some((marks.printed, false)),
        [Out::MarksKept { marks, .. }, Out::PlanNow(_)] => Some((marks.printed, true)),
        _ => None,
    };
    assert_eq!(
        marks(begun_on(&mut f, "qwer1234", &same)),
        Some((true, true))
    );
    assert_eq!(
        marks(begun_on(&mut f, "zxcv5678", &same)),
        Some((false, false))
    );
    assert_eq!(marks(begun_on(&mut f, "zxcv5678", "cd")), None);
}
