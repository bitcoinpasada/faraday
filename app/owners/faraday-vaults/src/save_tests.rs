//! Vaults' Save under a wallet's row: what it writes, and a refused put said in the note.

use faraday_app_test::{TestView, seen, with_show};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::vaults::{
    BackupLock, BackupRefusal, BackupSave, Bars, Change, Close, LockRefused, LockVault, Need, Part,
    SaveFrom, wallet_same,
};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Feature, Line};
use faraday_keys::vault::VaultId;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault::records::kind;

use crate::tests::{kept_open_for_tests, plan_save, plan_wallet, start};
use crate::{Msg, State, Vaults};

/// The words of each note `fx` gave.
fn said(fx: &faraday_app_test::Seen<Msg, crate::Out>) -> Vec<String> {
    with_show(|show| {
        fx.notes
            .iter()
            .map(|n| match n.words(show) {
                Line::Fixed(t) => t.to_owned(),
                Line::Filled(t) => t.as_str().to_owned(),
            })
            .collect()
    })
}

fn wallets_in(state: &State, id: VaultId) -> usize {
    state.open.store.records(id).of(kind::WALLET).count()
}

/// Invariant: Save under a wallet's row writes the wallet into the one open vault once: a second Save of a wallet the vault holds already writes no second record.
/// Regression: Save had no check of its own for a wallet held (the store refuses only a key held), so two presses before the marks were read again wrote the wallet twice.
/// Owner: app
#[test]
fn a_wallet_saved_twice_is_written_once() {
    let kit = faraday_testkit::kits()[0].clone();
    let view = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let wallet = cx.view.session.wallets()[0].id;
    let _ = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 1);
    let fx = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 1);
    assert!(fx.notes.is_empty());
}

/// Invariant: A sorted multisig is one wallet whatever order its keys are written in: Save under the row of one loaded with its keys in another order than the vault's record writes no second record.
/// Regression: The vault's wallet was compared by its written key order, so Save added the same wallet again (main 815e75d3c).
/// Owner: app
#[test]
fn a_sorted_multisig_in_another_key_order_is_not_saved_again() {
    let text = faraday_testkit::savings();
    let bare = text.split('#').next().unwrap_or_default().to_string();
    let keys: Vec<String> = bare
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|t| t.strip_suffix("))"))
        .unwrap_or_default()
        .split(',')
        .map(String::from)
        .collect();
    assert_eq!(keys.len(), 3);
    let swapped = format!("wsh(sortedmulti(2,{},{},{}))", keys[2], keys[1], keys[0]);
    let kit = faraday_testkit::TestWallet {
        id: "savings",
        name: "Savings",
        descriptor: swapped,
        cosigner: None,
        fee: 0,
    };
    let view = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let written =
        faraday_bip::policy::WalletPolicy::parse_any(faraday_app_test::test_compute(), &bare)
            .expect("the savings wallet");
    state.open.store.insert(
        id,
        faraday_vault::Record::new(kind::WALLET)
            .with(
                faraday_vault::records::field::WALLET,
                written.to_descriptor_checksummed().as_bytes(),
            )
            .with(faraday_vault::records::field::WALLET_NAME, b"Savings"),
    );
    let wallet = cx.view.session.wallets()[0].id;
    let _ = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 1, "the wallet was saved again");
}

/// Invariant: Save under a silent payments wallet's row writes its record into the one open vault once: a second Save writes no second record.
/// Regression: The silent branch wrote a record its own read did not take for the wallet (a descriptor where the vault holds silent records), so the held check missed it and every Save wrote another.
/// Owner: app
#[test]
fn a_silent_wallet_saved_twice_is_written_once() {
    let seed = faraday_testkit::test_seeds()[0];
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    assert!(
        keys.add_words(
            faraday_app_test::test_compute(),
            seed.words,
            seed.name,
            None
        )
        .is_ok()
    );
    let own = keys
        .silent_receiver(faraday_app_test::test_compute(), 0, 0)
        .expect("a receiver");
    let record = faraday_bip::silent_wallet::SilentWallet {
        network: faraday_bip::keys::Network::Mainnet,
        fingerprint: keys.info(0).expect("a key").fingerprint,
        account: 0,
        scan: own.scan_public_key(),
        spend: own.spend_public_key(),
        labels: 0,
    };
    let view = TestView::device()
        .with_selftest_passed()
        .with_silent_wallet(record);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let wallet = cx.view.session.wallets()[0].id;
    let fx = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    let name = cx.view.session.wallets()[0].name.clone();
    assert_eq!(
        said(&fx),
        vec![faraday_strings::fill(
            EN.vaults_is_in_the_vault,
            &[name.as_str()]
        )]
    );
    assert_eq!(wallets_in(&state, id), 1);
    let _ = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 1);
}

/// Invariant: Save under a wallet's row into a vault with no room for it writes nothing and says so in the note, in the vault's words for a record too large.
/// Regression: A refused Save did nothing at all, so the person was not told the wallet was not saved.
/// Owner: app
#[test]
fn a_wallet_save_into_a_full_vault_says_so() {
    let kit = faraday_testkit::kits()[0].clone();
    let view = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.store.lower_limit(1);
    let wallet = cx.view.session.wallets()[0].id;
    let fx = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 0);
    assert_eq!(said(&fx), vec![EN.vaults_slot_too_small.to_owned()]);
}

/// Invariant: Save under a wallet's row that arrives while a lock seals the vault writes nothing and says the vault is being sealed.
/// Regression: The Save arriving during the lock was written and wiped unsealed, or refused without a word.
/// Owner: app
#[test]
fn a_wallet_save_during_a_lock_says_the_vault_is_sealing() {
    let kit = faraday_testkit::kits()[0].clone();
    let view = TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_answers(faraday_kernel::session::ANSWER_POOL)
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.edited(id);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close {
                seal: true,
                idle: false,
            })),
        ),
        &cx,
    ));
    assert!(state.seal.sealing());
    let wallet = cx.view.session.wallets()[0].id;
    let fx = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 0);
    assert_eq!(said(&fx), vec![EN.vault_save_sealing.to_owned()]);
}

/// Invariant: Save under the row of a silent payments wallet whose loaded key gives another scan or spend point than the record writes nothing and says which key contradicts it.
/// Regression: Save kept the held check of `main`'s `vault_save_wallet` and dropped its silent record check, so a record the loaded key contradicts was written into the vault.
/// Owner: app
#[test]
fn a_silent_record_a_loaded_key_contradicts_is_not_saved() {
    let seeds = faraday_testkit::test_seeds();
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    for seed in &seeds[..2] {
        assert!(
            keys.add_words(
                faraday_app_test::test_compute(),
                seed.words,
                seed.name,
                None
            )
            .is_ok()
        );
    }
    let other = keys
        .silent_receiver(faraday_app_test::test_compute(), 1, 0)
        .expect("a receiver");
    let fp = keys.info(0).expect("a key").fingerprint;
    // The first seed's fingerprint over the second seed's points.
    let record = faraday_bip::silent_wallet::SilentWallet {
        network: faraday_bip::keys::Network::Mainnet,
        fingerprint: fp,
        account: 0,
        scan: other.scan_public_key(),
        spend: other.spend_public_key(),
        labels: 0,
    };
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(seeds[0])
        .with_silent_wallet(record);
    let cx = view.ctx();
    assert_eq!(cx.view.session.wallets().len(), 1);
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let wallet = cx.view.session.wallets()[0].id;
    let fx = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 0);
    let named = faraday_organisms::fp_text(fp.0);
    assert_eq!(
        said(&fx),
        vec![
            faraday_text::Text::fill(EN.wallet_silent_differs, &[&named])
                .as_str()
                .to_owned()
        ]
    );
}

/// Invariant: Save under a key's row into a vault with no room for it writes nothing and says so in the note, in the vault's words for a record too large.
/// Regression: A refused key Save did nothing at all, so the person was not told the key was not saved.
/// Owner: app
#[test]
fn a_key_save_into_a_full_vault_says_so() {
    let seed = faraday_testkit::test_seeds()[0];
    let view = TestView::device().with_selftest_passed().with_key(seed);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.store.lower_limit(1);
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let fx = seen(Vaults::update(
        &mut state,
        Msg::SaveKey(faraday_kernel::KeyId::minted(0), fp),
        &cx,
    ));
    assert_eq!(state.open.store.records(id).of(kind::KEY).count(), 0);
    assert_eq!(said(&fx), vec![EN.vaults_slot_too_small.to_owned()]);
}

/// Invariant: Back up's Save into a vault with no room for the seed writes nothing and is answered refused, naming the vault the toast names and the vault's reason.
/// Regression: A refused Save into answered as saved, or with no vault named, so the checklist marked the item done or the toast could not say which vault refused.
/// Owner: app
#[test]
fn a_backup_save_into_a_full_vault_is_refused_naming_it() {
    use faraday_kernel::vaults::{BackupRefused, Done, PutRefusal};
    let seed = faraday_testkit::test_seeds()[0];
    let view = TestView::device().with_selftest_passed().with_key(seed);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.store.lower_limit(1);
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::BackupSave(Box::new(BackupSave {
                without: Vec::new(),
                ..key_save(id, fp, false)
            }))),
        ),
        &cx,
    ));
    assert_eq!(state.open.store.records(id).of(kind::KEY).count(), 0);
    // The name the vault shows on Vaults' list, as the update left it.
    let shown = state.open.name_of(id).cloned().expect("the vault's name");
    assert!(!shown.is_empty());
    let answers: Vec<_> = fx
        .dones
        .into_iter()
        .filter_map(|(_, d)| match d {
            faraday_kernel::Done::Vaults(Done::BackupSave(a)) => Some(a.stopped),
            _ => None,
        })
        .collect();
    assert_eq!(
        answers,
        vec![Some(BackupRefused {
            vault: shown,
            why: BackupRefusal::Put(PutRefusal::NoRoom),
        })]
    );
}

/// A Save into vault `id` of session key 0, `fp`, with its passphrase where `with`.
fn key_save(id: VaultId, fp: Fingerprint, with: bool) -> BackupSave {
    let name = faraday_keys::fp_text(fp);
    BackupSave {
        vault: id,
        wallet: wallet_same(&faraday_testkit::musig_policy().expect("a wallet")),
        parts: vec![(
            Need {
                part: Part::Seed(0),
                is: Some(Text::of(&format!(
                    "{}{}",
                    if with { 'p' } else { 'k' },
                    &*name
                ))),
                more: None,
            },
            SaveFrom::Key(faraday_kernel::KeyId::minted(0), fp, with),
        )],
        bars: Bars::default(),
        replace: false,
        wrote: Vec::new(),
        without: Vec::new(),
        plan: None,
    }
}

/// `change` sent to the owner and its answer.
pub(crate) fn asked<C: faraday_kernel::shared::Change>(
    state: &mut State,
    change: C,
    cx: &Ctx<'_>,
) -> C::Done {
    let id = ChangeId {
        generation: 0,
        n: 1,
    };
    let fx = seen(Vaults::update(state, Msg::Given(id, change.into()), cx));
    let done = fx.dones.into_iter().map(|(_, d)| d).next();
    done.and_then(|d| C::take(d).ok()).expect("an answer")
}

/// The lock's question of vault `id`, whose plan is what `save` puts in it.
fn lock_of(state: &State, save: &BackupSave) -> BackupLock {
    BackupLock {
        vaults: vec![LockVault {
            number: 0,
            id: state.open.store.vault_id(save.vault).expect("open"),
            needs: save.parts.iter().map(|p| p.0.clone()).collect(),
            bars: Bars::default(),
            wrote: Vec::new(),
        }],
        plan: {
            let (policy, shape) = plan_wallet();
            plan_save(&policy, &shape, Vec::new())
        },
    }
}

/// Invariant: A backup's Lock and write is taken once its vault holds what the plan puts in it, and has the lock seal the vault though nothing changed in it since it was opened; the key deleted from the vault after the save, it is refused, naming the vault and the seed, and marks nothing.
/// Regression: The save's own mark stood for what the vault holds, so a stick was written without the key; or a vault locked by itself and unlocked again was let go unsealed and its stick could never be written.
/// Owner: app
#[test]
fn a_backups_lock_asks_what_the_vault_holds_now() {
    let seed = faraday_testkit::test_seeds()[0];
    let view = TestView::device().with_selftest_passed().with_key(seed);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let ask = lock_of(&state, &key_save(id, fp, false));
    let lacks = Err(LockRefused::Lacks(0, Part::Seed(0)));
    assert_eq!(asked(&mut state, ask, &cx), lacks);
    assert!(!state.open.changed(id), "a refusal marks nothing");
    let saved = asked(&mut state, key_save(id, fp, false), &cx);
    assert_eq!(saved.stopped, None);
    assert_eq!(saved.wrote.len(), 1);
    state.open.taken_back(id);
    assert!(!state.open.changed(id), "as one locked and unlocked again");
    let ask = lock_of(&state, &key_save(id, fp, false));
    assert_eq!(asked(&mut state, ask, &cx), Ok(()));
    assert!(state.open.changed(id), "the lock seals it");
    let at = state.open.store.records(id).of(kind::KEY).next();
    let (at, _) = at.expect("the key's record");
    state.open.store.remove(id, at);
    let ask = lock_of(&state, &key_save(id, fp, false));
    assert_eq!(asked(&mut state, ask, &cx), lacks);
    let mut ask = lock_of(&state, &key_save(id, fp, false));
    ask.vaults[0].id = [9; 32];
    let locked = Err(LockRefused::NotOpen(0));
    assert_eq!(asked(&mut state, ask, &cx), locked, "one locked meanwhile");
}

/// Invariant: A thing the plan puts in the vault that cannot be written from here (its key not loaded) is answered as still lacking.
/// Regression: It was left out in silence and the save answered whole, so the item read done.
/// Owner: app
#[test]
fn a_backup_save_says_what_it_could_not_write() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let mut save = key_save(id, Fingerprint([1, 2, 3, 4]), false);
    save.parts[0].1 = SaveFrom::Nowhere;
    let why = asked(&mut state, save, &cx).stopped.map(|r| r.why);
    assert_eq!(why, Some(BackupRefusal::Lacks(Part::Seed(0))));
}

/// Invariant: A backup's Save into writes a seed's record without what the person left out of it, and whole where nothing was left out.
/// Regression: The choice made on the sheet dropped on its way, so the codex32 set went into the vault all the same.
/// Owner: app
#[test]
fn a_backup_save_writes_the_record_without_what_was_left_out() {
    use faraday_vault::records::field;
    const SET: [&str; 2] = [
        "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
        "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
    ];
    for without in [false, true] {
        let view = TestView::device()
            .with_selftest_passed()
            .with_codex32_key(&SET);
        let cx = view.ctx();
        let mut state = start(&view);
        let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
        let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
        let left = if without {
            vec![(fp, field::KEY_CODEX32)]
        } else {
            Vec::new()
        };
        let _ = Vaults::update(
            &mut state,
            Msg::Given(
                ChangeId {
                    generation: 0,
                    n: 1,
                },
                AnyChange::Vaults(Change::BackupSave(Box::new(BackupSave {
                    without: left,
                    ..key_save(id, fp, false)
                }))),
            ),
            &cx,
        );
        let sets: Vec<bool> = state
            .open
            .store
            .records(id)
            .of(kind::KEY)
            .map(|(_, r)| r.has(field::KEY_CODEX32))
            .collect();
        assert_eq!(sets, vec![!without]);
    }
}
