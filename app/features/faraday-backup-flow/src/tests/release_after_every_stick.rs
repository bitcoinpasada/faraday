//! Write: the keys held for the backup are released once every stick is written, and not before.

use faraday_app_test::{TestView, changed, seen};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::StepFlow;
use faraday_kernel::session::{self, WaitingItem};
use faraday_kernel::shared::AnyChange;
use faraday_plan::{At, What};
use faraday_testkit::test_seeds;
use faraday_text::Text;

use super::plan_after_lock::{answers, at_lock, past_the_lock, plan_of, written as one_written};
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
        seen(f.release_written(&f, &cx)).changes.is_empty(),
        "one stick of two written releases nothing"
    );
    let other = cx.view.session.key(held[1]).expect("the key").fingerprint;
    assert!(f.keeps(fp) && !f.keeps(other), "this key alone is kept");
    f.slots[1].written = Some(written());
    let changes = seen(f.release_written(&f, &cx)).changes;
    assert_eq!(changes.len(), 1, "only the wallet's key is released");
    assert!(!f.keeps(fp), "every stick written keeps none");
    let mut beside = BackupFlow::with_plan(Kind::Wallet, Plan::default());
    beside.made = true;
    if let Some(part) = beside.wallet.as_mut() {
        part.held.push(Text::of(&fp.to_string()));
    }
    f.beside.push(beside);
    assert!(
        seen(f.release_written(&f, &cx)).changes.is_empty(),
        "another wallet's backup with the key is not written"
    );
    f.beside.clear();
    let (change, _) = changed(changes.into_iter().next().expect("one change"));
    assert!(matches!(
        change,
        AnyChange::Session(session::Change::Release(session::Release(k))) if k == ours
    ));
}

/// The fingerprints of the keys not here that `fx` asks the session to release.
fn away(fx: faraday_kernel::FlowFx<BackupFlow>) -> Vec<Fingerprint> {
    let mut changes = seen(fx).changes;
    if changes.is_empty() {
        return Vec::new();
    }
    assert_eq!(changes.len(), 1);
    match changed(changes.remove(0)).0 {
        AnyChange::Session(session::Change::ReleaseAway(session::ReleaseAway(away))) => away,
        _ => panic!("the keys not here are released"),
    }
}

/// Invariant: A backup whose every stick is written, on show or beside another, has the session release its keys that are not here, and not one that another backup here still keeps.
/// Regression: Only the keys in the session were released, and Lock and write takes them all out: typed back after the last stick, the key signed nothing.
/// Owner: app
#[test]
fn a_key_that_is_not_here_is_released_with_the_last_stick() {
    let (free, kept) = (Fingerprint([1; 4]), Fingerprint([2; 4]));
    let view = TestView::device();
    let mut done = one_written(past_the_lock(|h| h.held = vec![free, kept]));
    assert!(done.all_written());
    assert_eq!(away(done.release_written(&done, &view.ctx())), [free, kept]);

    done.beside.push(past_the_lock(|h| h.held = vec![kept]));
    assert_eq!(away(done.release_written(&done, &view.ctx())), [free]);

    let mut shown = BackupFlow::new(Kind::Gpg);
    shown.beside = vec![one_written(past_the_lock(|h| h.held = vec![free]))];
    let its = shown.release_done(&[], &view.ctx());
    assert_eq!(away(its), [free]);
    let known = shown.all_done();
    assert!(
        away(shown.release_done(&known, &view.ctx())).is_empty(),
        "once"
    );
}

/// Invariant: A plan changed after the lock so that the one stick not written is no longer in it releases the wallet's keys, as the last stick written does.
/// Regression: The release was sent only where a stick's write ended, so the backup said Done and its key signed nothing.
/// Owner: app
#[test]
fn a_plan_without_its_last_unwritten_stick_releases_the_keys() {
    let key = Fingerprint([1; 4]);
    let mut two_sticks = at_lock();
    two_sticks.push((At::Stick(1, 0), vec![What::VaultStick(0)]));
    let mut f = one_written(past_the_lock(|h| {
        h.held = vec![key];
        h.answers = answers(two_sticks);
    }));
    assert!(f.slots.len() == 2 && f.keeps(key));
    let view = TestView::device();
    let fx = f.own(plan_of(answers(at_lock())), &view.ctx());
    assert!(f.all_written(), "the stick left in the plan is written");
    assert_eq!(away(fx), [key]);
}
