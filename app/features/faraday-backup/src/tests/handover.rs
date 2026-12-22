//! What Lock and write hands the backup flow of the wallet's vaults and seeds, for the copy into a
//! vault added after the lock (`docs/BACKUP-FLOW.md` §15.8).

use faraday_app_test::{TestView, changed, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{WalletSource, WalletView};
use faraday_kernel::vaults::{BackupRefusal, BackupRefused, Change, PutRefusal};
use faraday_kernel::{AnyChange, Ctx, StepFlow, WalletId};
use faraday_keys::{Keys, fp_text};
use faraday_plan::{Answers, At, Item, Spot, Tag, What};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{Held, checklist, on};
use crate::tests_plan::{shelf, shelf_with};
use crate::{BackUp, Handover, Out, Own, Refusal};

/// The first test seed with a passphrase, and its single-key wallet.
fn with_a_passphrase() -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    let words = faraday_testkit::test_seeds()[0].words;
    let fp = keys
        .add_words_with(c, words, "a passphrase", "Key", None)
        .expect("the key");
    let path = "m/84'/1'/0'".parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &path).expect("its xpub");
    let policy = WalletPolicy::parse_any(c, &format!("wpkh([{fp}/84h/1h/0h]{xpub}/<0;1>/*)"))
        .expect("a wallet");
    let wallet = WalletView {
        id: WalletId::minted(0),
        name: Text::of("Savings"),
        policy,
        source: WalletSource::Made,
        checked: true,
        network: Network::Testnet,
        ticks: Vec::new(),
    };
    Held::of(keys, vec![wallet]).with_first_key()
}

/// The plan that keeps the seed, its passphrase and the wallet in each of `n` vaults, a stick each.
fn in_vaults(n: usize) -> Answers {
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

fn wallet_record(policy: &WalletPolicy) -> Record {
    let text = policy.to_descriptor_checksummed();
    Record::new(kind::WALLET).with(field::WALLET, text.as_bytes())
}

/// The checklist of [`in_vaults`]' plan, as an open vault saved it.
fn planned(held: &Held, n: usize) -> BackUp {
    planned_as(held, &in_vaults(n))
}

fn planned_as(held: &Held, answers: &Answers) -> BackUp {
    let policy = &held.wallets_ref()[0].policy;
    let saved = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf(policy, answers)));
    checklist(&on(&saved, held))
}

/// Save into on plan vault `v`, answered `done`: whether each key sent goes with its passphrase.
fn save_into(
    flow: &mut BackUp,
    v: usize,
    done: Result<(), BackupRefused>,
    cx: &Ctx<'_>,
) -> Vec<bool> {
    let _ = flow.own(Own::Open(Item::Vault(v)), cx);
    let mut asked = seen(flow.forward(cx).expect("Save into"));
    assert_eq!(asked.changes.len(), 1);
    let (change, _) = changed(asked.changes.remove(0));
    let AnyChange::Vaults(Change::BackupSave(save)) = change else {
        panic!("a save asked")
    };
    let _ = flow.own(Own::VaultSaved(done), cx);
    save.keys.iter().map(|k| k.2).collect()
}

/// The envelopes made ready, then Lock and write.
fn lock_and_write(flow: &mut BackUp, cx: &Ctx<'_>) -> Result<Handover, Refusal> {
    let _ = flow.own(Own::Open(Item::Envelopes), cx);
    assert!(flow.forward(cx).is_ok());
    let _ = flow.own(Own::Open(Item::Sticks), cx);
    let outs = seen(flow.forward(cx)?).outs;
    let Some(Out::LockAndWrite(h)) = outs.into_iter().next() else {
        panic!("the checklist is handed over")
    };
    Ok(*h)
}

/// Invariant: Lock and write hands over each seed's fingerprint without its passphrase, which finds the seed's words in a vault that keeps them alone.
/// Regression: Nothing carried it, and the lock wipes the seed it is worked out from, so a vault added later could not take the words from the vault that holds them.
/// Owner: app
#[test]
fn the_handover_names_each_seed_without_its_passphrase() {
    let held = with_a_passphrase();
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf_with(Vec::new())));
    let cx = on(&view, &held);
    let mut flow = planned(&held, 1);
    let _ = save_into(&mut flow, 0, Ok(()), &cx);
    let handed = lock_and_write(&mut flow, &cx).expect("handed over");
    let mut bare = Keys::on(Network::Testnet, true);
    let words = faraday_testkit::test_seeds()[0].words;
    let bare = bare
        .add_words(test_compute(), words, "Key", None)
        .expect("the words alone");
    assert_eq!(handed.base, vec![fp_text(bare)]);
}

/// Invariant: What a vault held is handed over as it was before the backup's first Save into it, a save refused part way and pressed again included.
/// Regression: It was read again at the second press, so what the first had written counted as the person's own and stayed in the vault when the plan took it out.
/// Owner: app
#[test]
fn a_vault_is_handed_over_with_what_it_held_before_the_first_save() {
    let held = with_a_passphrase();
    let ours = &held.wallets_ref()[0].policy;
    let other = WalletPolicy::parse_any(test_compute(), &faraday_testkit::savings()).expect("one");
    let first = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf_with(vec![wallet_record(&other)])));
    let then = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf_with(vec![
            wallet_record(&other),
            wallet_record(ours),
        ])));
    let mut flow = planned(&held, 1);
    let refused = BackupRefused {
        vault: Text::of("Home"),
        why: BackupRefusal::Put(PutRefusal::NoRoom),
    };
    let _ = save_into(&mut flow, 0, Err(refused), &on(&first, &held));
    let cx = on(&then, &held);
    let _ = save_into(&mut flow, 0, Ok(()), &cx);
    let handed = lock_and_write(&mut flow, &cx).expect("handed over");
    let vault = handed.opens.first().expect("the plan's vault");
    assert_eq!(
        vault.before,
        vec![Text::of(&format!("w{}", other.checksum()))]
    );
}

/// Invariant: Lock and write is refused while two vaults of the plan are one open vault, and says to unlock every vault.
/// Regression: The one vault stood for both, so its file alone went to both sticks and the plan's second vault was never made.
/// Owner: app
#[test]
fn two_vaults_of_the_plan_are_never_one_open_vault() {
    let held = with_a_passphrase();
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf_with(Vec::new())));
    let cx = on(&view, &held);
    let mut flow = planned(&held, 2);
    let _ = save_into(&mut flow, 0, Ok(()), &cx);
    let _ = save_into(&mut flow, 1, Ok(()), &cx);
    assert!(matches!(
        lock_and_write(&mut flow, &cx),
        Err(Refusal::UnlockFirst)
    ));
}

/// Invariant: Save into sends a seed with its passphrase only for the vault the plan keeps the passphrase in, and alone for another vault of the same seed.
/// Regression: A passphrase in one vault of the plan was saved into every vault that holds the seed, so whoever opens the second can spend alone, against the plan.
/// Owner: app
#[test]
fn a_passphrase_is_saved_only_into_the_vault_the_plan_keeps_it_in() {
    let held = with_a_passphrase();
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf_with(Vec::new())));
    let cx = on(&view, &held);
    let mut answers = in_vaults(2);
    let second = answers.map.iter_mut().flatten().nth(1).expect("Vault 2");
    second.holds[0].0 = What::Seed(0);
    let mut flow = planned_as(&held, &answers);
    let sent = [0, 1].map(|v| save_into(&mut flow, v, Ok(()), &cx));
    assert_eq!(sent, [vec![true], vec![false]]);
}
