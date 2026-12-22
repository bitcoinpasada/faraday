//! What Back up's Save into and its Lock and write make of a wallet and a plan the vault holds
//! already (`docs/BACKUP-FLOW.md` §10.2): the wallet in any order of its keys is held, and a plan
//! that is not the plan as it is now is not.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{
    self, BackupLock, BackupSave, Bars, Change, LockRefused, LockVault, Need, Part, Plan,
    PlanChange, SaveFrom, plan_token, wallet_same, wallet_token,
};
use faraday_kernel::{AnyChange, ChangeId, Feature};
use faraday_plan::text::plan_digest;
use faraday_plan::{Answers, Shape};
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{kept_open_for_tests, plan_save, plan_wallet, start};
use crate::save_tests::asked;
use crate::state::HeldCopy;
use crate::{Msg, Out, Vaults};

/// The need of the plan `answers`.
fn plan_need(policy: &WalletPolicy, shape: &Shape, answers: &Answers) -> Need {
    let seeds: Vec<_> = shape.seeds.iter().map(|s| s.name.clone()).collect();
    let digest = plan_digest(&answers.to_text(), &seeds);
    Need {
        part: Part::Plan,
        is: Some(plan_token(&wallet_same(policy), &digest)),
        more: None,
    }
}

/// Invariant: Lock and write puts the plan as it is now into a vault of the plan that keeps an older one.
/// Regression: Any plan of the wallet passed for the plan, so a vault locked before the plan changed was written to its stick with the old places.
/// Owner: app
#[test]
fn lock_and_write_replaces_an_old_plan() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let (policy, shape) = plan_wallet();
    let old = plan_save(&policy, &shape, Vec::new());
    let mut now = old.answers.clone();
    now.set_places(&shape, now.places + 1);
    let need = plan_need(&policy, &shape, &now);
    let record = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, old.wallet_text.as_bytes())
        .with(field::PLAN_ANSWERS, old.answers.to_text().as_bytes());
    state.open.store.insert(id, record).expect("room");
    let ask = BackupLock {
        vaults: vec![LockVault {
            number: 0,
            id: state.open.store.vault_id(id).expect("open"),
            needs: vec![need],
            bars: Bars::default(),
            wrote: Vec::new(),
        }],
        plan: {
            let mut plan = plan_save(&policy, &shape, Vec::new());
            plan.answers = now.clone();
            plan
        },
    };
    assert_eq!(asked(&mut state, ask, &cx), Ok(()));
    let plans = state.open.store.records(id).of(kind::PLAN);
    let kept: Vec<_> = plans
        .filter_map(|(_, r)| Answers::from_text(&shape, r.public_text(field::PLAN_ANSWERS)?))
        .collect();
    assert!(kept == vec![now]);
}

/// Invariant: A plan saved into the open vaults that keep it is told as an edit, so that who read their copies as they differed reads them again, and a save that changed no copy tells nothing.
/// Regression: Nobody was told, so Back up went on saying that the open vaults keep different copies of the plan after the save had made them one, and Lock and write stayed refused.
/// Owner: app
#[test]
fn a_plan_saved_is_told() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let (policy, shape) = plan_wallet();
    for (n, tells) in [(1, true), (2, false)] {
        let save = PlanChange::Save(Box::new(plan_save(&policy, &shape, Vec::new())));
        let change = AnyChange::Vaults(Change::Plan(Plan(Box::new(save))));
        let given = Msg::Given(ChangeId { generation: 0, n }, change);
        let fx = seen(Vaults::update(&mut state, given, &cx));
        let edited = |o: &Out| matches!(o, Out::Shared(Changed::Vaults(vaults::Changed::Edited(v))) if *v == id);
        assert_eq!(fx.outs.iter().any(edited), tells);
    }
}

/// Invariant: A wallet the vault holds with its keys in another order is held: Save into writes no second record and lacks nothing.
/// Regression: The wallet was told by its description as written, so the save lacked it at every press and the backup could never be finished.
/// Owner: app
#[test]
fn a_wallet_held_in_another_key_order_is_held() {
    let (policy, _) = plan_wallet();
    let text = policy.to_descriptor();
    let inner = text.trim_start_matches("wsh(sortedmulti(2,");
    let mut keys: Vec<&str> = inner.trim_end_matches(')').split(',').collect();
    keys.reverse();
    let swapped = format!("wsh(sortedmulti(2,{}))", keys.join(","));
    let swapped = WalletPolicy::parse_any(test_compute(), &swapped).expect("a wallet");
    assert_ne!(swapped.id(), policy.id());

    let mut kit = faraday_testkit::kits()[0].clone();
    kit.descriptor = String::from(&*policy.to_descriptor_checksummed());
    let view = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let held = Record::new(kind::WALLET).with(
        field::WALLET,
        swapped.to_descriptor_checksummed().as_bytes(),
    );
    state.open.store.insert(id, held).expect("room");
    let same = wallet_same(&policy);
    let save = BackupSave {
        vault: id,
        parts: vec![(
            Need {
                part: Part::Wallet,
                is: Some(wallet_token(&same)),
                more: None,
            },
            SaveFrom::Wallet(cx.view.session.wallets()[0].id),
        )],
        wallet: same,
        bars: Bars::default(),
        replace: false,
        wrote: Vec::new(),
        without: Vec::new(),
        plan: None,
    };
    let saved = asked(&mut state, save, &cx);
    assert_eq!((saved.stopped, saved.wrote), (None, Vec::new()));
    assert_eq!(state.open.store.records(id).of(kind::WALLET).count(), 1);
}

/// Invariant: Lock and write is refused as for a locked vault while a vault of the plan is a copy held at Open this copy?.
/// Regression: The copy counted as open, the lock then closed it unread, and the backup went on past its lock with no file for that vault's sticks.
/// Owner: app
#[test]
fn a_copy_held_at_the_question_is_no_open_vault() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let (policy, shape) = plan_wallet();
    let vault = LockVault {
        number: 0,
        id: state.open.store.vault_id(id).expect("open"),
        needs: Vec::new(),
        bars: Bars::default(),
        wrote: Vec::new(),
    };
    state.open.held = state.open.each.pop().map(|vault| HeldCopy {
        vault,
        prior: None,
        key_file: None,
    });
    let ask = BackupLock {
        vaults: vec![vault],
        plan: plan_save(&policy, &shape, Vec::new()),
    };
    assert_eq!(asked(&mut state, ask, &cx), Err(LockRefused::NotOpen(0)));
}
