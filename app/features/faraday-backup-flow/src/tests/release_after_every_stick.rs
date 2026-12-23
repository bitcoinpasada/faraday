//! Write: the keys held for the backup are released once every stick is written, and not before.

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::session::{self, WaitingItem};
use faraday_kernel::shared::AnyChange;
use faraday_testkit::test_seeds;
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::{BackupFlow, Plan, VaultPlan};

fn written() -> crate::Written {
    crate::Written {
        stick: Text::of("id"),
        label: Text::of("USB"),
        serial: None,
        time: None,
        files: Vec::new(),
    }
}

/// Invariant: The session is asked to release a key held for the wallet's backup only once every stick of the plan is written, all of them or none, and a key the wallet does not hold is not released.
/// Regression: Nothing sent Release, so a key whose backup was written stayed held until power-off; or one stick written released the key before its other copies existed.
/// Owner: app
#[test]
fn the_held_key_is_released_only_when_every_stick_is_written() {
    let v = TestView::device()
        .with_key(test_seeds()[0])
        .with_key(test_seeds()[1])
        .with_held_key()
        .with_held_key();
    let cx = v.ctx();
    let held: Vec<_> = cx
        .view
        .session
        .waiting()
        .iter()
        .filter_map(|w| match w {
            WaitingItem::Held(id) => Some(*id),
            WaitingItem::Psbt(_) => None,
        })
        .collect();
    assert_eq!(held.len(), 2, "both keys are held");
    let ours = held[0];
    let fp = cx.view.session.key(ours).expect("the key").fingerprint;
    let plan = Plan {
        places: vec![vec![0], vec![0]],
        vaults: vec![VaultPlan::default()],
        ..Plan::default()
    };
    let mut f = BackupFlow::with_plan(Kind::Wallet, plan);
    f.step = Step::Write;
    f.made = true;
    if let Some(part) = f.wallet.as_mut() {
        // The plan keeps no file on a stick.
        part.owed = Some(Vec::new());
        part.held.push(Text::of(&fp.to_string()));
    }
    assert_eq!(f.slots.len(), 2);
    f.slots[0].written = Some(written());
    assert!(
        seen(f.release_written(&cx)).changes.is_empty(),
        "one stick of two written releases nothing"
    );
    let other = cx.view.session.key(held[1]).expect("the key").fingerprint;
    assert!(f.keeps(fp) && !f.keeps(other), "this key alone is kept");
    f.slots[1].written = Some(written());
    let changes = seen(f.release_written(&cx)).changes;
    assert_eq!(changes.len(), 1, "only the wallet's key is released");
    assert!(!f.keeps(fp), "every stick written keeps none");
    let mut beside = BackupFlow::with_plan(Kind::Wallet, Plan::default());
    beside.made = true;
    if let Some(part) = beside.wallet.as_mut() {
        part.held.push(Text::of(&fp.to_string()));
    }
    f.beside.push(beside);
    assert!(
        seen(f.release_written(&cx)).changes.is_empty(),
        "another wallet's backup with the key is not written"
    );
    f.beside.clear();
    let (change, _) = changed(changes.into_iter().next().expect("one change"));
    assert!(matches!(
        change,
        AnyChange::Session(session::Change::Release(session::Release(k))) if k == ours
    ));
}
