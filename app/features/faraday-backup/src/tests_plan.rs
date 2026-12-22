//! The plan the open vaults keep for the wallet, as a person backing it up would notice: Back up
//! begins from the last plan saved, refuses a Make over a plan of the other key order, and puts
//! the plan in the vaults when the checklist is made.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::Zeroizing;
use faraday_kernel::session::{WalletSource, WalletView};
use faraday_kernel::vaults;
use faraday_kernel::{Carried, Edits, StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{Held, begun, on};
use crate::{BackUp, Own, Refusal};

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
    Held::of(
        Keys::on(Network::Testnet, true),
        vec![WalletView {
            id: WalletId::minted(0),
            name: Text::of("Savings"),
            policy: policy.clone(),
            source: WalletSource::Made,
            checked: true,
            network: Network::Testnet,
            ticks: Vec::new(),
        }],
    )
}

/// An open vault holding one plan record of `policy`, with these answers.
pub(crate) fn shelf(policy: &WalletPolicy, answers: &faraday_plan::Answers) -> Shelf {
    shelf_named(policy, answers, &[])
}

/// The same, with the places' names the record kept.
fn shelf_named(policy: &WalletPolicy, answers: &faraday_plan::Answers, names: &[&str]) -> Shelf {
    let Shelf(mut store, id) = empty_shelf();
    let mut record = Record::new(kind::PLAN)
        .with(
            field::PLAN_WALLET,
            policy.to_descriptor_checksummed().as_bytes(),
        )
        .with(field::PLAN_ANSWERS, answers.to_text().as_bytes());
    for name in names {
        record.push(field::PLAN_PLACE, name.as_bytes());
    }
    assert!(store.insert(id, record).is_some());
    Shelf(store, id)
}

/// The same vault holding `records`: every call opens the one vault, by its identifier.
pub(crate) fn shelf_with(records: Vec<Record>) -> Shelf {
    let Shelf(mut store, id) = empty_shelf();
    for r in records {
        assert!(store.insert(id, r).is_some());
    }
    Shelf(store, id)
}

/// Another empty vault open, the current one.
pub(crate) fn another_shelf() -> Shelf {
    let (store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    Shelf(store, id)
}

/// An open vault holding two copies of `policy`'s plan, with these answers each: copies that
/// differ where `a` and `b` do.
pub(crate) fn shelf_twice(
    policy: &WalletPolicy,
    a: &faraday_plan::Answers,
    b: &faraday_plan::Answers,
) -> Shelf {
    let Shelf(mut store, id) = shelf(policy, a);
    let record = Record::new(kind::PLAN)
        .with(
            field::PLAN_WALLET,
            policy.to_descriptor_checksummed().as_bytes(),
        )
        .with(field::PLAN_ANSWERS, b.to_text().as_bytes());
    assert!(store.insert(id, record).is_some());
    Shelf(store, id)
}

/// One vault open, the current one, that keeps no plan yet.
#[expect(
    clippy::disallowed_methods,
    reason = "the test makes and opens a vault file, which in the app only the vault owners do"
)]
pub(crate) fn empty_shelf() -> Shelf {
    let mut store = OpenVaults::default();
    let file = StretchJob::make(
        [1; 16],
        Text::of("t"),
        faraday_vault::Cost {
            memory_kib: 64 * 1024,
            passes: 3,
            lanes: faraday_vault::file::LANES,
        },
        SecretText::of("abc"),
        Zeroizing::new([9; SEAL_RANDOM_LEN]),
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

/// The answers a begun backup of `policy` starts from, with the files in the other form.
pub(crate) fn saved_answers(policy: &WalletPolicy, split: bool) -> faraday_plan::Answers {
    let view = TestView::device().with_selftest_passed();
    let held = held_of(policy);
    let cx = on(&view, &held);
    let flow = begun(&cx);
    let mut answers = flow.answers().clone();
    answers.form = [false, true];
    answers.split = split;
    answers
}

/// Invariant: Back up for a wallet begins from the plan an open vault saved for it, not from the defaults.
/// Regression: Begin ignored the open vaults, so every backup began from the defaults and the person's earlier answers were asked again.
/// Owner: app
#[test]
fn back_up_begins_from_the_plan_a_vault_saved() {
    let (policy, _) = wallets();
    let saved = saved_answers(&policy, false);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf(&policy, &saved)));
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let flow = begun(&cx);
    assert_eq!(flow.answers().form, [false, true]);
    assert!(!flow.other_order());
}

/// Invariant: A vault keeping the wallet's plan for the same keys in another order, whose shares the wallet does not read, refuses Make the checklist, so the plan and its shares are not lost.
/// Regression: Make went ahead and the plan written over the other order's lost the shares only that plan held (main 5e729c7e7).
/// Owner: app
#[test]
fn a_plan_of_the_other_key_order_refuses_a_make() {
    let (policy, other) = wallets();
    let saved = saved_answers(&policy, true);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf(&policy, &saved)));
    let held = held_of(&other);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert!(flow.other_order());
    assert!(matches!(flow.forward(&cx), Err(Refusal::OtherKeyOrder)));
    // The wallet whose order the plan was kept for makes its checklist.
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert!(!flow.other_order());
    assert!(flow.forward(&cx).is_ok());
}

/// Invariant: Make the checklist puts the plan in the open vaults: one change to the vault owner (what it holds is the owner's test).
/// Regression: Back up never asked for a save, so a plan was lost with the session and no vault ever kept one.
/// Owner: app
#[test]
fn make_the_checklist_saves_the_plan() {
    let (policy, _) = wallets();
    let view = TestView::device().with_selftest_passed();
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let (mut flow, _) = <BackUp as StepFlow>::start(&mut Carried::empty(), &cx);
    drop(flow.own(
        Own::Begin {
            wallet: WalletId::minted(0),
            from: crate::From::Wallet,
        },
        &cx,
    ));
    let fx = flow.forward(&cx).expect("the checklist is made");
    assert_eq!(
        seen(fx).changes.len(),
        1,
        "the plan goes to the vault owner"
    );
}

/// Invariant: A vault opened after Back up began, keeping the wallet's plan for the other key order, refuses Make the checklist at the press.
/// Regression: The other key order was read once at Begin, so a vault unlocked later was not counted and the plan saved over its shares came back refused with no word.
/// Owner: app
#[test]
fn a_vault_opened_later_with_the_other_key_orders_plan_refuses_the_make() {
    use faraday_kernel::Notice;
    use faraday_kernel::shared::Changed;
    let (policy, other) = wallets();
    let saved = saved_answers(&policy, true);
    let held = held_of(&other);
    let first = TestView::device().with_selftest_passed();
    let mut flow = begun(&on(&first, &held));
    assert!(!flow.other_order());
    let shelf = shelf(&policy, &saved);
    let id = shelf.1;
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf));
    let cx = on(&view, &held);
    drop(flow.notice(
        &Notice::Shared(&Changed::Vaults(vaults::Changed::Opened(id))),
        &cx,
    ));
    assert!(matches!(flow.forward(&cx), Err(Refusal::OtherKeyOrder)));
}

/// Invariant: A save the open vaults refuse is said, and the board's edits wait for the next save; one they take clears the edits.
/// Regression: The refusal was dropped with no word, and the edits were forgotten whether or not any vault kept them.
/// Owner: app
#[test]
fn a_refused_plan_save_is_said_and_keeps_the_boards_edits() {
    let (policy, _) = wallets();
    let view = TestView::device().with_selftest_passed();
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    flow.note_edit(faraday_plan::Edit::Clear(faraday_plan::At::Software));
    let fx = seen(flow.own(Own::PlanSaved(Err(vaults::PlanRefusal::NoRoom)), &cx));
    assert_eq!(fx.notes.len(), 1);
    assert_eq!(flow.edits().len(), 1);
    let fx = seen(flow.own(Own::PlanSaved(Ok(())), &cx));
    assert!(fx.notes.is_empty());
    assert!(flow.edits().is_empty());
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
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf_named(
            &policy,
            &saved,
            &["Home", "Bank", "Office"],
        )));
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert_eq!(flow.answers().places, 3);
    let board = |p| Own::Board(crate::board::BoardPress::RemovePlace(p));
    drop(flow.own(Own::Board(crate::board::BoardPress::Customize), &cx));
    // The place holds something, so the first press asks and the second removes it.
    drop(flow.own(board(0), &cx));
    drop(flow.own(board(0), &cx));
    assert_eq!(flow.answers().places, 2);
    let sent = saves(seen(flow.forward(&cx).expect("the checklist")).changes);
    assert_eq!(
        sent.first().map(|s| s.names.clone()),
        Some(vec!["Bank".to_string(), "Office".to_string()])
    );
}

/// Invariant: A change made while a save waits for its answer is not sent until the answer comes, and is then sent once with the edits that came after the first save's.
/// Regression: Every change sent its own save at once, so two were in flight and the board's edits were applied to the notes twice.
/// Owner: app
#[test]
fn a_change_while_a_save_waits_is_sent_after_its_answer() {
    let (policy, _) = wallets();
    let view = TestView::device().with_selftest_passed();
    let held = held_of(&policy);
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    // The first save is on its way; a change comes before its answer.
    assert_eq!(
        saves(seen(flow.forward(&cx).expect("the checklist")).changes).len(),
        1
    );
    flow.note_edit(faraday_plan::Edit::Clear(faraday_plan::At::Software));
    assert!(saves(seen(flow.plan_fx(&cx)).changes).is_empty());
    // The answer to the first, which carried no edit, leaves the one that came after.
    let next = saves(seen(flow.own(Own::PlanSaved(Ok(())), &cx)).changes);
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].edits.len(), 1);
    assert_eq!(flow.edits().len(), 1);
    let last = saves(seen(flow.own(Own::PlanSaved(Ok(())), &cx)).changes);
    assert!(last.is_empty());
    assert!(flow.edits().is_empty());
}

/// A key with a Seed XOR set of two parts, and the plan a vault saved for its wallet after `old`
/// sets were replaced by new parts (each old set kept, as the plan keeps them).
fn xor_key_with_old_sets(old: usize) -> (Held, Option<Shelf>) {
    use faraday_kernel::session::Read;
    let held = crate::tests::held("Spending", true, 2);
    if old == 0 {
        return (held, None);
    }
    let policy = held
        .wallet(WalletId::minted(0))
        .expect("the wallet")
        .policy
        .clone();
    let view = TestView::device().with_selftest_passed();
    let flow = begun(&on(&view, &held));
    let mut answers = flow.answers().clone();
    for k in 0..old {
        let k = k as u8;
        let next = faraday_plan::xor::Xor {
            seed: 0,
            parts: vec![[1, 1, 1, k], [2, 2, 2, k]],
        };
        assert!(answers.make_new_parts(flow.shape(), 0, next).is_some());
    }
    assert_eq!(answers.old_sets(0).count(), old);
    let shelf = shelf(&policy, &answers);
    (held, Some(shelf))
}

/// The parts a person's second split of the key would make.
fn fresh_parts() -> Vec<[u8; 4]> {
    vec![[7, 7, 7, 7], [8, 8, 8, 8]]
}

/// Invariant: A key that has a Seed XOR set takes new parts while the saved plan keeps fewer than four old sets of it, the old set staying in the plan as one more.
/// Regression: Back up did not read the saved plan before the split, so every key with a set was refused new parts (reverting `parts_refusal` to refuse whenever the key has a set fails this).
/// Owner: app
#[test]
fn a_saved_plan_with_room_takes_new_parts() {
    let (held, shelf) = xor_key_with_old_sets(3);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf.expect("a saved plan")));
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert_eq!(flow.answers().old_sets(0).count(), 3);
    assert!(
        flow.refuses(&Own::MakeParts { seed: 0 }, &cx.view)
            .is_none()
    );
    let made = Own::PartsMade {
        seed: 0,
        parts: fresh_parts(),
    };
    let told = seen(flow.own(made, &cx));
    assert!(told.notes.is_empty());
    assert_eq!(flow.answers().old_sets(0).count(), 4);
    assert_eq!(
        flow.answers().xor(0).map(|x| x.parts.clone()),
        Some(fresh_parts())
    );
}

/// Invariant: A key whose saved plan already keeps four old Seed XOR sets is refused new parts at the press, and parts that arrive anyway are dropped with the toast, so the plan never forgets parts the person still holds.
/// Regression: The old sets were not counted past this visit's, so a fifth set was taken and the plan dropped parts the person still held on paper (removing the room check in `parts_refusal` fails this).
/// Owner: app
#[test]
fn a_saved_plan_at_four_old_sets_refuses_new_parts() {
    let (held, shelf) = xor_key_with_old_sets(4);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf.expect("a saved plan")));
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert!(matches!(
        flow.refuses(&Own::MakeParts { seed: 0 }, &cx.view),
        Some(Refusal::NoMoreOldParts)
    ));
    let before = flow.answers().clone();
    let made = Own::PartsMade {
        seed: 0,
        parts: fresh_parts(),
    };
    assert!(flow.refuses(&made, &cx.view).is_none());
    let told = seen(flow.own(made, &cx));
    assert_eq!(*flow.answers(), before);
    assert_eq!(told.notes.len(), 1);
    assert_eq!(flow.parts_of(0), 2);
}

/// Invariant: A key with a Seed XOR set and no saved plan takes new parts, as `main` did: the starting plan keeps no old set, so there is room.
/// Regression: The refusal of every key that has a set also refused one whose plan was never saved (the whole-set refusal in `parts_refusal` fails this).
/// Owner: app
#[test]
fn a_key_with_no_saved_plan_takes_new_parts() {
    let (held, _) = xor_key_with_old_sets(0);
    let view = TestView::device().with_selftest_passed();
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    assert!(
        flow.refuses(&Own::MakeParts { seed: 0 }, &cx.view)
            .is_none()
    );
    let made = Own::PartsMade {
        seed: 0,
        parts: fresh_parts(),
    };
    assert!(seen(flow.own(made, &cx)).notes.is_empty());
    assert_eq!(flow.parts_of(0), 2);
    assert_eq!(
        flow.answers().xor(0).map(|x| x.parts.clone()),
        Some(fresh_parts())
    );
}

/// Invariant: When new Seed XOR parts are made after the plan was saved, the next save names the set they replaced, so the notes on its parts follow them to the kept old parts.
/// Regression: The replaced set was not sent, so a note on a part stayed on the same part number of the new set (`note_replaced` not called in `parts_made` fails this).
/// Owner: app
#[test]
fn a_save_after_new_parts_names_the_set_they_replaced() {
    let (held, _) = xor_key_with_old_sets(0);
    let view = TestView::device().with_selftest_passed();
    let cx = on(&view, &held);
    let mut flow = begun(&cx);
    let first = saves(seen(flow.forward(&cx).expect("the checklist")).changes);
    assert!(first[0].replaced.is_empty());
    let old = flow.answers().xor(0).cloned().expect("the key's set");
    drop(flow.own(Own::PlanSaved(Ok(())), &cx));
    let made = Own::PartsMade {
        seed: 0,
        parts: fresh_parts(),
    };
    let sent = saves(seen(flow.own(made, &cx)).changes);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].replaced, vec![(0, old)]);
}

/// Invariant: A Save into the vault refused is said in a toast that names the vault and gives the vault's reason, here a vault with no room.
/// Regression: The refusal said only that something failed, so the person could not tell which of the plan's vaults refused or why.
/// Owner: app
#[test]
fn a_refused_save_into_names_the_vault_and_why() {
    use faraday_kernel::vaults::{BackupRefusal, BackupRefused, PutRefusal};
    use faraday_kernel::{Line, Worded};
    let refusal = Refusal::VaultNotSaved(BackupRefused {
        vault: Text::of("Home vault"),
        why: BackupRefusal::Put(PutRefusal::NoRoom),
    });
    let said = faraday_app_test::with_show(|show| match refusal.words(show) {
        Line::Fixed(t) => t.to_owned(),
        Line::Filled(t) => t.as_str().to_owned(),
    });
    assert_eq!(
        said,
        format!(
            "Not saved into Home vault: {}",
            faraday_strings::EN.vaults_slot_too_small
        )
    );
}
