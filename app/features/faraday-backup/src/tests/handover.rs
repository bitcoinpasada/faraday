//! What Lock and write hands the backup flow of the wallet's vaults and seeds, for the copy into a
//! vault added after the lock (`docs/BACKUP-FLOW.md` §15.8).

use faraday_app_test::{TestView, changed, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::vaults::{
    BackupRefusal, BackupRefused, BackupSaved, Change, Gap, Known, KnownRecord, LockRefused, Name,
    Need, Part, PutRefusal, SaveFrom, wallet_same,
};
use faraday_kernel::{AnyChange, Ctx, StepFlow};
use faraday_keys::{Keys, fp_text};
use faraday_plan::{Answers, At, Item, Spot, Tag, What};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{Held, Run, Seen, checklist_run, go_on, is_done, items, on, stopped, tell, wallet_of};
use crate::tests_plan::{Shelf, another_shelf, shelf, shelf_with};
use crate::{Handover, KeepPress, Out, Own, Refusal, Step};

/// The first test seed with a passphrase, and its single-key wallet.
pub(super) fn with_a_passphrase() -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    let words = faraday_testkit::test_seeds()[0].words;
    let fp = keys
        .add_words_with(c, words, "a passphrase", "Key", None)
        .expect("the key");
    let path = "m/84'/1'/0'".parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &path).expect("its xpub");
    let descriptor = format!("wpkh([{fp}/84h/1h/0h]{xpub}/<0;1>/*)");
    let wallet = wallet_of("Savings", &descriptor, Network::Testnet);
    Held::of(keys, vec![wallet]).with_first_key()
}

/// The plan that keeps the seed, its passphrase and the wallet in each of `n` vaults, a stick each.
pub(super) fn in_vaults(n: usize) -> Answers {
    let secret = |w| (w, Tag::Secret);
    let vaults = (0..n).map(|v| Spot {
        at: At::Vault(v),
        holds: vec![secret(What::SeedPassphrase(0)), (What::Wallet, Tag::Public)],
    });
    let places = (0..n).map(|v| Spot {
        at: At::Place(v),
        holds: vec![secret(What::VaultStick(v))],
    });
    Answers {
        places: n,
        map: Some(vaults.chain(places).collect()),
        ..Answers::default()
    }
}

/// The plan that keeps the wallet's description alone, in one vault on a stick.
pub(super) fn sealed_description() -> Answers {
    let mut answers = in_vaults(1);
    let vault = answers.map.iter_mut().flatten().next().expect("the vault");
    vault.holds.remove(0);
    answers
}

/// The checklist of the plan the open vault keeps ([`sealed_description`]) with everything done but
/// Write to sticks, which is open.
pub(super) fn at_the_sticks(cx: &Ctx<'_>) -> Run {
    let mut state = checklist_run(cx);
    let list = items(state.inner());
    assert_eq!(list, [Item::Vault(0), Item::Envelopes, Item::Sticks]);
    let _ = save_into(&mut state, 0, None, cx);
    let _ = tell(&mut state, cx, Own::Next(Item::Envelopes));
    let _ = tell(&mut state, cx, Own::Open(Item::Sticks));
    assert_eq!(state.inner().at(), Step::Item(Item::Sticks));
    state
}

fn wallet_record(policy: &WalletPolicy) -> Record {
    let text = policy.to_descriptor_checksummed();
    Record::new(kind::WALLET).with(field::WALLET, text.as_bytes())
}

/// The checklist of [`in_vaults`]' plan, as an open vault saved it.
fn planned(held: &Held, n: usize) -> Run {
    planned_as(held, &in_vaults(n))
}

/// The checklist of the plan `answers`, as an open vault saved it.
pub(super) fn planned_as(held: &Held, answers: &Answers) -> Run {
    let policy = &held.wallets_ref()[0].policy;
    let saved = with(shelf(policy, answers));
    checklist_run(&on(&saved, held))
}

/// The device with this vault open.
pub(super) fn with(shelf: Shelf) -> TestView {
    TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf))
}

/// Save into on plan vault `v` as the vault owner answers it: everything sent is held and is this
/// backup's, or the description alone where it was `stopped` part way. Asked first what of a key's
/// set goes in with it, the sheet's Save is pressed. Whether each seed sent goes with its
/// passphrase.
pub(super) fn save_into(
    state: &mut Run,
    v: usize,
    stopped: Option<BackupRefused>,
    cx: &Ctx<'_>,
) -> Vec<bool> {
    let _ = tell(state, cx, Own::Open(Item::Vault(v)));
    let mut asked = go_on(state, cx);
    if state.inner().keeping().is_some() {
        asked = tell(state, cx, Own::Keep(KeepPress::Save));
    }
    assert_eq!(asked.changes.len(), 1);
    let (change, _) = changed(asked.changes.remove(0));
    let AnyChange::Vaults(Change::BackupSave(save)) = change else {
        panic!("a save asked")
    };
    let took = |p: &&(Need, SaveFrom)| stopped.is_none() || p.0.part == Part::Wallet;
    let wrote: Vec<Name> = save
        .parts
        .iter()
        .filter(took)
        .filter_map(|p| p.0.is.clone())
        .collect();
    let holds = wrote.iter().cloned();
    let done = BackupSaved {
        holds: holds.map(|n| KnownRecord::of(n, Known::Plans)).collect(),
        wrote,
        stopped,
    };
    let _ = tell(state, cx, Own::VaultSaved(done));
    let with = |from: &SaveFrom| match from {
        SaveFrom::Key(_, _, with) => Some(*with),
        _ => None,
    };
    save.parts.iter().filter_map(|p| with(&p.1)).collect()
}

/// The envelopes made ready, then Lock and write, its question to the vaults answered `answer`.
pub(super) fn locks(state: &mut Run, answer: Result<(), LockRefused>, cx: &Ctx<'_>) -> Seen {
    let _ = tell(state, cx, Own::Next(Item::Envelopes));
    let _ = tell(state, cx, Own::Open(Item::Sticks));
    let mut asked = go_on(state, cx);
    assert!(asked.outs.is_empty(), "nothing locks before the answer");
    let (change, _) = changed(asked.changes.remove(0));
    assert!(matches!(change, AnyChange::Vaults(Change::BackupLock(_))));
    tell(state, cx, Own::LockAnswered(answer))
}

/// The same: what is handed over, or how many lines say why not.
pub(super) fn lock_and_write(
    state: &mut Run,
    answer: Result<(), LockRefused>,
    cx: &Ctx<'_>,
) -> Result<Handover, usize> {
    let told = locks(state, answer, cx);
    match told.outs.into_iter().next() {
        Some(Out::LockAndWrite(h)) => Ok(*h),
        _ => Err(told.notes.len()),
    }
}

/// Invariant: Lock and write hands over each seed's fingerprint without its passphrase, which finds the seed's words in a vault that keeps them alone.
/// Regression: Nothing carried it, and the lock wipes the seed it is worked out from, so a vault added later could not take the words from the vault that holds them.
/// Owner: app
#[test]
fn the_handover_names_each_seed_without_its_passphrase() {
    let held = with_a_passphrase();
    let view = with(shelf_with(Vec::new()));
    let cx = on(&view, &held);
    let mut state = planned(&held, 1);
    let _ = save_into(&mut state, 0, None, &cx);
    let handed = lock_and_write(&mut state, Ok(()), &cx).expect("handed over");
    let mut bare = Keys::on(Network::Testnet, true);
    let words = faraday_testkit::test_seeds()[0].words;
    let bare = bare
        .add_words(test_compute(), words, "Key", None)
        .expect("the words alone");
    assert_eq!(handed.base, vec![fp_text(bare)]);
}

/// Invariant: What a vault held is handed over as it was before the backup's first Save into it, a save refused part way and pressed again included, with the keys of the other wallets it holds.
/// Regression: It was read again at the second press, so what the first had written counted as the person's own and stayed in the vault when the plan took it out; and a key another wallet in the vault needs was not named, so it could be taken out with this backup's.
/// Owner: app
#[test]
fn a_vault_is_handed_over_with_what_it_held_before_the_first_save() {
    let held = with_a_passphrase();
    let ours = &held.wallets_ref()[0].policy;
    let other = WalletPolicy::parse_any(test_compute(), &faraday_testkit::savings()).expect("one");
    let first = with(shelf_with(vec![wallet_record(&other)]));
    let then = with(shelf_with(vec![wallet_record(&other), wallet_record(ours)]));
    let mut state = planned(&held, 1);
    let refused = BackupRefused {
        vault: Text::of("Home"),
        why: BackupRefusal::Put(PutRefusal::NoRoom),
    };
    let _ = save_into(&mut state, 0, Some(refused), &on(&first, &held));
    let cx = on(&then, &held);
    let _ = save_into(&mut state, 0, None, &cx);
    let handed = lock_and_write(&mut state, Ok(()), &cx).expect("handed over");
    let vault = handed.opens.first().expect("the plan's vault");
    assert_eq!(
        vault.before,
        vec![Name::wallet(&wallet_same(&other)).to_text()]
    );
    let names = |p: &WalletPolicy| {
        let fps = p.keys().iter().filter_map(|k| k.fingerprint());
        fps.map(fp_text).collect::<Vec<_>>()
    };
    let others = |fp: &Text| vault.others.contains(fp);
    assert!(names(&other).iter().all(others), "{:?}", vault.others);
    assert!(!names(ours).iter().any(others), "{:?}", vault.others);
}

/// Invariant: With a vault of the plan locked again after its save, and another vault open, Lock and write hands nothing over; with it open again it does.
/// Regression: The vault left out was sealed by no lock, so its stick was written from the file as it was before the save.
/// Owner: app
#[test]
fn a_vault_of_the_plan_that_is_not_open_is_not_handed_over() {
    let held = with_a_passphrase();
    let view = with(shelf_with(Vec::new()));
    let mut state = planned(&held, 1);
    let _ = save_into(&mut state, 0, None, &on(&view, &held));
    let elsewhere = with(another_shelf());
    let cx = on(&elsewhere, &held);
    for answer in [Err(LockRefused::NotOpen(0)), Ok(())] {
        assert_eq!(lock_and_write(&mut state, answer, &cx).err(), Some(1));
    }
    // Open again, the same press hands it over.
    let cx = on(&view, &held);
    assert!(lock_and_write(&mut state, Ok(()), &cx).is_ok());
}

/// Invariant: An open vault that is one of the plan's already is not saved into as another: the press says which it is, that vault's item stays done, and the other stays to do.
/// Regression: The one vault stood for both, both items read done, and Lock and write asked for every vault to be unlocked, which no unlock could satisfy.
/// Owner: app
#[test]
fn two_vaults_of_the_plan_are_never_one_open_vault() {
    let held = with_a_passphrase();
    let view = with(shelf_with(Vec::new()));
    let cx = on(&view, &held);
    let mut state = planned(&held, 2);
    let _ = save_into(&mut state, 0, None, &cx);
    let _ = tell(&mut state, &cx, Own::Open(Item::Vault(1)));
    let why = stopped(&state, &cx);
    assert!(matches!(why, Some(Refusal::VaultTaken(0))));
    assert!(go_on(&mut state, &cx).changes.is_empty());
    let done = [0, 1].map(|v| is_done(&state, Item::Vault(v)));
    assert_eq!(done, [true, false]);
}

/// Invariant: A vault's item reads done while the vault holds what the plan puts in it: the vaults changed, and the open vault without the key and the description now, it is to do again, and Lock and write the vaults refuse hands nothing over.
/// Regression: The item stayed done by the mark of its save, so the vault was sealed and its stick written without the key.
/// Owner: app
#[test]
fn a_vaults_item_is_to_do_again_once_the_vault_lacks_something() {
    let held = with_a_passphrase();
    let view = with(shelf_with(Vec::new()));
    let cx = on(&view, &held);
    let mut state = planned(&held, 1);
    let _ = save_into(&mut state, 0, None, &cx);
    assert!(is_done(&state, Item::Vault(0)));
    let lacks = Err(LockRefused::Lacks(0, Gap::Missing(Part::Seed(0))));
    assert_eq!(lock_and_write(&mut state, lacks, &cx).err(), Some(1));
    assert!(
        !is_done(&state, Item::Vault(0)),
        "read again from the vault"
    );
}

/// Invariant: Save into sends a seed with its passphrase only for the vault the plan keeps the passphrase in, and alone for another vault of the same seed.
/// Regression: A passphrase in one vault of the plan was saved into every vault that holds the seed, so whoever opens the second can spend alone, against the plan.
/// Owner: app
#[test]
fn a_passphrase_is_saved_only_into_the_vault_the_plan_keeps_it_in() {
    let held = with_a_passphrase();
    let view = with(shelf_with(Vec::new()));
    let cx = on(&view, &held);
    let mut answers = in_vaults(2);
    let second = answers.map.iter_mut().flatten().nth(1).expect("Vault 2");
    second.holds[0].0 = What::Seed(0);
    let mut state = planned_as(&held, &answers);
    let first = save_into(&mut state, 0, None, &cx);
    let view = with(another_shelf());
    let sent = [first, save_into(&mut state, 1, None, &on(&view, &held))];
    assert_eq!(sent, [vec![true], vec![false]]);
}
