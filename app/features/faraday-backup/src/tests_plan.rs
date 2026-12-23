//! The plan the open vaults keep for the wallet, as a person backing it up would notice: Back up
//! begins from the last plan saved, refuses a Make over a plan of the other key order, and puts
//! the plan in the vaults when the checklist is made.

use faraday_app_test::{TestView, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::Zeroizing;
use faraday_kernel::vaults;
use faraday_kernel::{Edits, StepFlow};
use faraday_keys::Keys;
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::board::BoardPress;
use crate::tests::split_parts::split_kept;
use crate::tests::{Held, Run, begun_run, go_on, held, on, planned_run, refused, tell, wallet_of};
use crate::{Own, Refusal, Step};

pub(crate) struct Shelf(OpenVaults, VaultId);

impl Shelf {
    /// The open vault's handle, as a notice of it opened names it.
    pub(crate) fn id(&self) -> VaultId {
        self.1
    }
}

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// The testkit's 2 of 3 wallet with its keys in the written order, and with the first and last
/// swapped (a sorted multisig is the same wallet either way).
pub(crate) fn wallets() -> (WalletPolicy, WalletPolicy) {
    let c = test_compute();
    let text = faraday_testkit::savings();
    let bare = text.split('#').next().unwrap_or_default().to_string();
    let inner = bare
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|t| t.strip_suffix("))"))
        .unwrap_or_default();
    let keys: Vec<&str> = inner.split(',').collect();
    assert_eq!(keys.len(), 3);
    let swapped = format!("wsh(sortedmulti(2,{},{},{}))", keys[2], keys[1], keys[0]);
    (
        WalletPolicy::parse_any(c, &bare).expect("a wallet"),
        WalletPolicy::parse_any(c, &swapped).expect("the same wallet"),
    )
}

pub(crate) fn held_of(policy: &WalletPolicy) -> Held {
    let text = policy.to_descriptor_checksummed();
    Held::of(
        Keys::on(Network::Testnet, true),
        vec![wallet_of("Savings", &text, Network::Testnet)],
    )
}

/// An open vault holding one plan record of `policy`, with these answers.
pub(crate) fn shelf(policy: &WalletPolicy, answers: &faraday_plan::Answers) -> Shelf {
    shelf_named(policy, answers, &[])
}

/// The record a vault keeps of `policy`'s plan, with these answers.
fn plan_record(policy: &WalletPolicy, answers: &str) -> Record {
    let text = policy.to_descriptor_checksummed();
    Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, text.as_bytes())
        .with(field::PLAN_ANSWERS, answers.as_bytes())
}

/// The same, with the places' names the record kept.
fn shelf_named(policy: &WalletPolicy, answers: &faraday_plan::Answers, names: &[&str]) -> Shelf {
    let mut record = plan_record(policy, &answers.to_text());
    for name in names {
        record.push(field::PLAN_PLACE, name.as_bytes());
    }
    shelf_with(vec![record])
}

/// Another vault than [`shelf`]'s open, the current one, holding one plan record of `policy`.
pub(crate) fn shelf_elsewhere(policy: &WalletPolicy, answers: &faraday_plan::Answers) -> Shelf {
    let Shelf(mut store, id) = another_shelf();
    let record = plan_record(policy, &answers.to_text());
    assert!(store.insert(id, record).is_some());
    Shelf(store, id)
}

/// The same vault holding `records`: every call opens the one vault, by its identifier.
pub(crate) fn shelf_with(records: Vec<Record>) -> Shelf {
    let (store, id) = faraday_testkit::open_vault_of(records).expect("a vault");
    Shelf(store, id)
}

/// Another empty vault open, the current one.
#[expect(
    clippy::disallowed_methods,
    reason = "the test makes and opens a vault file, which in the app only the vault owners do"
)]
pub(crate) fn another_shelf() -> Shelf {
    let mut store = OpenVaults::default();
    let cost = faraday_vault::Cost {
        memory_kib: *faraday_vault::kdbx::MEMORY_KIB.start(),
        passes: 1,
        lanes: 1,
    };
    let random = Zeroizing::new([9; SEAL_RANDOM_LEN]);
    let file = StretchJob::make(
        [1; 16],
        Text::of("t"),
        cost,
        SecretText::of("abc"),
        random,
        None,
    )
    .run(test_compute())
    .into_made()
    .unwrap_or_default();
    let stretched = StretchJob::open(file, SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    Shelf(store, id)
}

/// An open vault holding two copies of `policy`'s plan, with these answers each: copies that
/// differ where `a` and `b` do.
pub(crate) fn shelf_twice(policy: &WalletPolicy, a: &str, b: &str) -> Shelf {
    shelf_with(vec![plan_record(policy, a), plan_record(policy, b)])
}

/// One vault open, the current one, that keeps no plan yet.
pub(crate) fn empty_shelf() -> Shelf {
    shelf_with(Vec::new())
}

/// The answers a begun backup of `policy` starts from, with the files in the other form.
pub(crate) fn saved_answers(policy: &WalletPolicy, split: bool) -> faraday_plan::Answers {
    let view = TestView::device().with_selftest_passed();
    let held = held_of(policy);
    let cx = on(&view, &held);
    let mut answers = begun_run(&cx).inner().answers().clone();
    answers.form = [false, true];
    answers.split = split;
    answers
}

/// Invariant: A vault keeping the wallet's plan for the same keys in another order, whose shares the wallet does not read, refuses Make the checklist, so the plan and its shares are not lost; the wallet whose order it was kept for makes its checklist.
/// Regression: Make went ahead and the plan written over the other order's lost the shares only that plan held (main 5e729c7e7).
/// Owner: app
#[test]
fn a_plan_of_the_other_key_order_refuses_a_make() {
    let (policy, other) = wallets();
    let saved = saved_answers(&policy, true);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf(&policy, &saved)));
    for (wallet, refuses) in [(&other, true), (&policy, false)] {
        let held = held_of(wallet);
        let cx = on(&view, &held);
        let mut state = begun_run(&cx);
        let why = refused(&mut state, &cx, || Own::Checklist);
        assert_eq!(matches!(why, Some(Refusal::OtherKeyOrder)), refuses);
        assert_eq!(state.inner().at() == Step::Plan, refuses);
    }
}

/// Invariant: A plan save the open vaults refuse is said, and the board's edits go again with the next save; those a vault took do not.
/// Regression: The refusal was dropped with no word, and the edits were forgotten whether or not any vault kept them, so the notes on a place taken off stayed.
/// Owner: app
#[test]
fn a_refused_plan_save_is_said_and_keeps_the_boards_edits() {
    let view = TestView::device().with_selftest_passed();
    let held = held_of(&wallets().0);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let remove = BoardPress::RemovePlace(0);
    for p in [BoardPress::Customize, remove, remove] {
        let _ = tell(&mut state, &cx, Own::Board(p));
    }
    // Make the checklist sends the save, and Change the plan with Make again sends the next.
    let mut edits = |answer| {
        let sent = saves(go_on(&mut state, &cx).changes);
        let said = tell(&mut state, &cx, Own::PlanSaved(answer)).notes.len();
        let _ = tell(&mut state, &cx, Own::ChangePlan);
        (sent[0].edits.len(), said)
    };
    let (first, said) = edits(Err(vaults::PlanRefusal::NoRoom));
    assert!(first > 0);
    assert_eq!(said, 1);
    assert_eq!(edits(Ok(())), (first, 0));
    assert_eq!(edits(Ok(())), (0, 0));
}

/// The saves a step sent to the vault owner, in order.
pub(crate) fn saves<M: faraday_kernel::Message>(
    changes: Vec<faraday_kernel::ChangeFor<M>>,
) -> Vec<vaults::PlanSave> {
    use faraday_kernel::shared::AnyChange;
    changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c).0 {
            AnyChange::Vaults(vaults::Change::Plan(vaults::Plan(change))) => match *change {
                vaults::PlanChange::Save(save) => Some(*save),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Invariant: A place the board removes takes its name with it: the saves that follow name the places after it as they were, on the places they have moved to.
/// Regression: The names were sent back as Begin read them, so after Home was removed the places holding Bank and Office were saved as Home and Bank.
/// Owner: app
#[test]
fn a_removed_place_takes_its_name_with_it() {
    let (policy, _) = wallets();
    let saved = saved_answers(&policy, false);
    let kept = shelf_named(&policy, &saved, &["Home", "Bank", "Office"]);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(kept));
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let mut state = begun_run(&cx);
    let remove = BoardPress::RemovePlace(0);
    // The place holds something, so the first press asks and the second removes it.
    for p in [BoardPress::Customize, remove, remove] {
        let _ = tell(&mut state, &cx, Own::Board(p));
    }
    let sent = saves(go_on(&mut state, &cx).changes);
    assert_eq!(sent[0].names, ["Bank", "Office"]);
}

/// The backup of a key with a Seed XOR set of two parts, begun on the plan a vault saved after
/// `old` sets were replaced by new parts (each old set kept, as the plan keeps them).
fn after_old_sets(old: u8) -> (Held, Run) {
    let held = held("Spending", true, 2);
    let shape = begun_run(&on(&TestView::device(), &held))
        .inner()
        .shape()
        .clone();
    let state = planned_run(&held, |a| {
        for k in 0..old {
            let next = faraday_plan::xor::Xor {
                seed: 0,
                parts: vec![[1, 1, 1, k], [2, 2, 2, k]],
            };
            assert!(a.make_new_parts(&shape, 0, next).is_some());
        }
    });
    assert_eq!(
        state.inner().answers().old_sets(0).count(),
        usize::from(old)
    );
    (held, state)
}

/// Invariant: A key that has a Seed XOR set takes new parts while the saved plan keeps fewer than four old sets of it, the old set staying in the plan as one more.
/// Regression: Back up did not read the saved plan before the split, so every key with a set was refused new parts.
/// Owner: app
#[test]
fn a_saved_plan_with_room_takes_new_parts() {
    let (held, mut state) = after_old_sets(3);
    let view = TestView::device();
    let cx = on(&view, &held);
    let press = Own::MakeParts { seed: 0, parts: 2 };
    assert!(state.inner().refuses(&press, &cx.view).is_none());
    let (fresh, made) = split_kept(&mut state, &cx, 1);
    assert!(tell(&mut state, &cx, made).notes.is_empty());
    let answers = state.inner().answers();
    assert_eq!(answers.old_sets(0).count(), 4);
    assert_eq!(answers.xor(0).map(|x| &x.parts[..]), Some(&fresh[..]));
}

/// Invariant: A key whose saved plan already keeps four old Seed XOR sets is refused new parts at the press, and parts that arrive anyway are dropped with the toast, so the plan never forgets parts the person still holds.
/// Regression: The old sets were not counted past this visit's, so a fifth set was taken and the plan dropped parts the person still held on paper.
/// Owner: app
#[test]
fn a_saved_plan_at_four_old_sets_refuses_new_parts() {
    let (held, mut state) = after_old_sets(4);
    let view = TestView::device();
    let cx = on(&view, &held);
    let before = state.inner().answers().clone();
    assert!(matches!(
        refused(&mut state, &cx, || Own::MakeParts { seed: 0, parts: 2 }),
        Some(Refusal::NoMoreOldParts)
    ));
    let made = Own::PartsMade {
        seed: 0,
        parts: vec![[7, 7, 7, 7], [8, 8, 8, 8]],
        kept: Ok(()),
    };
    assert_eq!(tell(&mut state, &cx, made).notes.len(), 1);
    assert_eq!(*state.inner().answers(), before);
}

/// Invariant: When new Seed XOR parts are made after the plan was saved, the next save names the set they replaced, so the notes on its parts follow them to the kept old parts.
/// Regression: The replaced set was not sent, so a note on a part stayed on the same part number of the new set.
/// Owner: app
#[test]
fn a_save_after_new_parts_names_the_set_they_replaced() {
    let (held, mut state) = after_old_sets(0);
    let view = TestView::device().with_selftest_passed();
    let cx = on(&view, &held);
    let first = saves(go_on(&mut state, &cx).changes);
    assert!(first[0].replaced.is_empty());
    let old = state.inner().answers().xor(0).cloned();
    let _ = tell(&mut state, &cx, Own::PlanSaved(Ok(())));
    let (_, made) = split_kept(&mut state, &cx, 1);
    let sent = saves(tell(&mut state, &cx, made).changes);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].replaced, [(0, old.expect("the key's set"))]);
}
