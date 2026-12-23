//! A plan kept in an open vault, written and read back (`plan.rs`).

use faraday_app_test::test_compute;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::Zeroizing;
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId};
use faraday_plan::{Answers, Seed, Shape};
use faraday_text::{Text, secret::SecretText};
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::plan::{self, NotSaved, PlanSource, Saved};

fn vault(store: &mut OpenVaults) -> VaultId {
    let file = StretchJob::make(
        [1; 16],
        Text::of("t"),
        faraday_vault::Cost {
            memory_kib: *faraday_vault::kdbx::MEMORY_KIB.start(),
            passes: 1,
            lanes: 1,
        },
        SecretText::of("abc"),
        Zeroizing::new([9; SEAL_RANDOM_LEN]),
        None,
    )
    .run(test_compute())
    .into_made()
    .unwrap_or_default();
    let stretched = StretchJob::open(file, SecretText::of("abc")).run(test_compute());
    store
        .adopt(stretched)
        .ok()
        .map(|(id, _)| id)
        .unwrap_or_else(|| unreachable!())
}

/// The testkit's 2 of 3 wallet with its keys in the written order, and with the first and last
/// swapped (a sorted multisig is the same wallet either way).
fn wallets() -> (WalletPolicy, WalletPolicy) {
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

fn shape(policy: &WalletPolicy) -> Shape {
    let fps = {
        let mut v = Vec::new();
        for f in policy.keys().iter().filter_map(|k| k.fingerprint()) {
            if !v.contains(&f) {
                v.push(f);
            }
        }
        v
    };
    Shape {
        m: 2,
        paths: Vec::new(),
        keys: fps.len(),
        seeds: fps
            .iter()
            .map(|f| Seed {
                name: faraday_keys::fp_text(*f),
                here: true,
                shares: false,
                passphrase: false,
                electrum: false,
            })
            .collect(),
        splits: true,
        vaults: 0,
        seed_alone_fails: true,
        text_files: false,
        silent: false,
        said: false,
    }
}

fn source<'a>(
    policy: &'a WalletPolicy,
    text: &'a str,
    answers: &'a Answers,
    names: &'a [String],
) -> PlanSource<'a> {
    PlanSource {
        wallet_text: text,
        policy,
        held: Vec::new(),
        shape: shape(policy),
        medium: "USB sticks",
        answers,
        names,
        extras: &[],
        notes: None,
        edits: &[],
        replaced: &[],
        seen: &[],
    }
}

fn plans(store: &OpenVaults, id: VaultId) -> usize {
    store.records(id).of(kind::PLAN).count()
}

/// Invariant: A plan saved into an open vault is one record of the wallet: saving it again as it is writes nothing, and saving it changed replaces it rather than adding a second.
/// Regression: The old record was left in place when the new one went in, so each save added a plan and the Backups list showed the wallet once per save.
/// Owner: app
#[test]
fn a_saved_plan_replaces_the_one_the_wallet_kept() {
    let c = test_compute();
    let mut store = OpenVaults::default();
    let id = vault(&mut store);
    let (policy, _) = wallets();
    let text = policy.to_descriptor_checksummed();
    let mut answers = Answers::defaults(&shape(&policy));
    let names = vec![String::from("Home"); answers.places];
    assert_eq!(
        plan::save(&mut store, c, id, &source(&policy, &text, &answers, &names)),
        Ok(Saved::Written)
    );
    assert_eq!(plans(&store, id), 1);
    assert_eq!(
        plan::save(&mut store, c, id, &source(&policy, &text, &answers, &names)),
        Ok(Saved::Kept)
    );
    answers.split = !answers.split;
    assert_eq!(
        plan::save(&mut store, c, id, &source(&policy, &text, &answers, &names)),
        Ok(Saved::Written)
    );
    assert_eq!(plans(&store, id), 1);
}

/// Invariant: A save into a vault that keeps two copies of the wallet's plan leaves one, though one of the two is the plan as it is now.
/// Regression: A copy that was the plan already ended the save, so an older one moved in beside it stayed, and the backup went on saying the vaults keep different copies whatever was pressed.
/// Owner: app
#[test]
fn a_save_makes_two_copies_of_a_plan_one() {
    let c = test_compute();
    let mut store = OpenVaults::default();
    let id = vault(&mut store);
    let (policy, _) = wallets();
    let text = policy.to_descriptor_checksummed();
    let answers = Answers::defaults(&shape(&policy));
    let names = vec![String::from("Home"); answers.places];
    let now = source(&policy, &text, &answers, &names);
    assert_eq!(plan::save(&mut store, c, id, &now), Ok(Saved::Written));
    let mut before = answers.clone();
    before.split = !before.split;
    let old = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, text.as_bytes())
        .with(field::PLAN_ANSWERS, before.to_text().as_bytes());
    store.insert(id, old).expect("room");
    assert_eq!(plans(&store, id), 2);
    assert_eq!(plan::save(&mut store, c, id, &now), Ok(Saved::Written));
    assert_eq!(plans(&store, id), 1);
    assert_eq!(plan::save(&mut store, c, id, &now), Ok(Saved::Kept));
}

/// Invariant: A plan kept for the same keys in another order, whose shares the wallet does not read, is neither written over nor forgotten.
/// Regression: The save replaced any record of the wallet, so the shares of the other order were lost with the record (main d43313d75).
/// Owner: app
#[test]
fn a_plan_for_the_other_key_order_is_not_written_over() {
    let c = test_compute();
    let mut store = OpenVaults::default();
    let id = vault(&mut store);
    let (policy, other) = wallets();
    let mut answers = Answers::defaults(&shape(&policy));
    answers.split = true;
    let names = vec![String::new(); answers.places];
    let text = policy.to_descriptor_checksummed();
    assert_eq!(
        plan::save(&mut store, c, id, &source(&policy, &text, &answers, &names)),
        Ok(Saved::Written)
    );
    assert!(plan::refused(&store, c, id, &other));
    assert!(!plan::refused(&store, c, id, &policy));
    let other_text = other.to_descriptor_checksummed();
    assert_eq!(
        plan::save(
            &mut store,
            c,
            id,
            &source(&other, &other_text, &answers, &names)
        ),
        Err(NotSaved::OtherOrder)
    );
    assert!(!plan::forget(&mut store, c, id, &other));
    assert_eq!(plans(&store, id), 1);
    assert!(plan::forget(&mut store, c, id, &policy));
    assert_eq!(plans(&store, id), 0);
}

/// Invariant: A plan record whose wallet or answers do not read (a vault file from a stick) is not another wallet's plan: a record of another wallet stays, one of this wallet that does not read is replaced, and nothing panics.
/// Regression: A record that did not parse stopped every save of every wallet in the vault.
/// Owner: app
#[test]
fn a_plan_record_that_does_not_read_is_left_alone() {
    let c = test_compute();
    let mut store = OpenVaults::default();
    let id = vault(&mut store);
    let (policy, _) = wallets();
    let bad_wallet = Record::new(kind::PLAN).with(field::PLAN_WALLET, b"not a wallet");
    let bad_answers = Record::new(kind::PLAN)
        .with(
            field::PLAN_WALLET,
            policy.to_descriptor_checksummed().as_bytes(),
        )
        .with(field::PLAN_ANSWERS, b"split\nvault x\n\xff");
    assert!(store.insert(id, bad_wallet).is_some());
    assert!(store.insert(id, bad_answers).is_some());
    let answers = Answers::defaults(&shape(&policy));
    let names = vec![String::new(); answers.places];
    assert!(!plan::refused(&store, c, id, &policy));
    let shape = shape(&policy);
    assert!(plan::extras_of(&store, c, id, &policy, &shape, &answers).is_empty());
    let text = policy.to_descriptor_checksummed();
    assert_eq!(
        plan::save(&mut store, c, id, &source(&policy, &text, &answers, &names)),
        Ok(Saved::Written)
    );
    // The record that is not a wallet's stays; the unreadable one of this wallet is replaced.
    assert_eq!(plans(&store, id), 2);
}

/// Invariant: A chart note edits the record kept for the wallet's own key order and leaves a record of the same wallet kept for the other order as it is.
/// Regression: The edit took every record of the wallet out and wrote one back, so the shares the other order's record held were lost with it.
/// Owner: app
#[test]
fn a_chart_note_leaves_the_other_key_orders_record() {
    use faraday_kernel::vaults::NoteEdit;
    use faraday_keys::vault::Staged;
    let c = test_compute();
    let mut store = OpenVaults::default();
    let id = vault(&mut store);
    let (policy, other) = wallets();
    let mut split = Answers::defaults(&shape(&policy));
    split.split = true;
    let plain = Answers::defaults(&shape(&other));
    let record = |p: &WalletPolicy, a: &Answers| {
        Record::new(kind::PLAN)
            .with(field::PLAN_WALLET, p.to_descriptor_checksummed().as_bytes())
            .with(field::PLAN_ANSWERS, a.to_text().as_bytes())
    };
    // The record of the wallet's own order first, then the one of the other order with shares.
    assert!(
        store
            .insert(id, Staged::Made(record(&other, &plain)))
            .is_some()
    );
    assert!(
        store
            .insert(id, Staged::Made(record(&policy, &split)))
            .is_some()
    );
    let edit = NoteEdit::Holder([1, 2, 3, 4], Text::of("Alice"));
    assert_eq!(
        plan::edit_notes(&mut store, c, id, &other, &edit),
        Ok(Saved::Written)
    );
    assert_eq!(plans(&store, id), 2);
    let kept = store
        .records(id)
        .of(kind::PLAN)
        .filter(|(_, r)| r.public_text(field::PLAN_ANSWERS) == Some(&*split.to_text()))
        .count();
    assert_eq!(kept, 1);
}

/// Invariant: A thing of the plan has one mark: a later one replaces it, and the other notes stay.
/// Regression: A sheet marked exposed after it was marked lost kept both marks, or its marking took the check of it away.
/// Owner: app
#[test]
fn a_later_mark_replaces_the_one_a_thing_had() {
    use faraday_kernel::vaults::NoteEdit;
    use faraday_plan::{At, Mark, Note, What};
    let c = test_compute();
    let mut store = OpenVaults::default();
    let id = vault(&mut store);
    let (policy, _) = wallets();
    let things = vec![(At::Place(0), What::Sheet)];
    let date = Text::of("2026-01-10");
    let checked = Note::Checked(At::Place(0), What::Sheet, date.clone());
    let answers = Answers::defaults(&shape(&policy));
    let record = Record::new(kind::PLAN)
        .with(
            field::PLAN_WALLET,
            policy.to_descriptor_checksummed().as_bytes(),
        )
        .with(field::PLAN_ANSWERS, answers.to_text().as_bytes())
        .with(field::PLAN_NOTE, checked.to_text().as_bytes());
    assert!(
        store
            .insert(id, faraday_keys::vault::Staged::Made(record))
            .is_some()
    );
    for mark in [Mark::Lost, Mark::Exposed] {
        let edit = NoteEdit::Marked {
            things: things.clone(),
            mark,
        };
        assert_eq!(
            plan::edit_notes(&mut store, c, id, &policy, &edit),
            Ok(Saved::Written)
        );
    }
    let notes: Vec<Text> = store
        .records(id)
        .of(kind::PLAN)
        .flat_map(|(_, r)| {
            r.public_all(field::PLAN_NOTE)
                .map(Text::from_utf8_lossy)
                .collect::<Vec<_>>()
        })
        .collect();
    let marked = Note::Marked(At::Place(0), What::Sheet, Mark::Exposed);
    assert_eq!(notes, [checked.to_text(), marked.to_text()]);
}

/// Invariant: A save keeps the places' names and the keys waiting for their backup that the record held, where the save names none.
/// Regression: A save wrote an empty name for every place and no `held` line over the record, and the names, kept nowhere else, were lost.
/// Owner: app
#[test]
fn a_save_keeps_the_names_and_held_keys_the_record_held() {
    let c = test_compute();
    let mut store = OpenVaults::default();
    let id = vault(&mut store);
    let (policy, _) = wallets();
    let text = policy.to_descriptor_checksummed();
    let mut answers = Answers::defaults(&shape(&policy));
    let mut names = vec![String::new(); answers.places];
    names[0] = String::from("Home");
    let fp = policy
        .keys()
        .iter()
        .find_map(|k| k.fingerprint())
        .expect("a key");
    let mut first = source(&policy, &text, &answers, &names);
    first.held = vec![fp];
    assert_eq!(plan::save(&mut store, c, id, &first), Ok(Saved::Written));
    answers.split = !answers.split;
    let none = vec![String::new(); answers.places];
    assert_eq!(
        plan::save(&mut store, c, id, &source(&policy, &text, &answers, &none)),
        Ok(Saved::Written)
    );
    let (_, r) = store.records(id).of(kind::PLAN).next().expect("the plan");
    assert_eq!(r.public_all(field::PLAN_PLACE).next(), Some(&b"Home"[..]));
    assert!(
        r.public_text(field::PLAN_ANSWERS)
            .is_some_and(|t| t.contains("held "))
    );
}

/// Invariant: A note on a part of the Seed XOR set that Make new parts replaced is kept on that part as the plan now keeps it, an old part, when the plan is saved; the part's note does not stay on a part of the new set.
/// Regression: The save followed the board's edits only, so after new parts were made a note on a part (a check date, a mark) read as a note on the same part number of the new set and the old part kept none (dropping `replaced` from the notes fold in `prepare` fails this).
/// Owner: app
#[test]
fn a_note_on_a_replaced_part_follows_it_to_the_kept_old_part() {
    use faraday_plan::xor::Xor;
    use faraday_plan::{At, Note, What};
    let c = test_compute();
    let mut store = OpenVaults::default();
    let id = vault(&mut store);
    let (policy, _) = wallets();
    let text = policy.to_descriptor_checksummed();
    let answers = Answers::defaults(&shape(&policy));
    let names = vec![String::new(); answers.places];
    let old = Xor {
        seed: 0,
        parts: vec![[1, 1, 1, 1], [2, 2, 2, 2]],
    };
    let note = Note::Checked(At::Place(0), What::xor_part(0, 1), Text::of("2026-11-01"));
    let mut src = source(&policy, &text, &answers, &names);
    let first = [note];
    src.notes = Some(&first);
    assert_eq!(plan::save(&mut store, c, id, &src), Ok(Saved::Written));
    let replaced = [(0, old)];
    let mut src = source(&policy, &text, &answers, &names);
    src.replaced = &replaced;
    assert_eq!(plan::save(&mut store, c, id, &src), Ok(Saved::Written));
    let kept: Vec<String> = store
        .records(id)
        .of(kind::PLAN)
        .flat_map(|(_, r)| {
            r.public_all(field::PLAN_NOTE)
                .map(|b| String::from_utf8_lossy(b).into_owned())
        })
        .collect();
    let moved = Note::Checked(
        At::Place(0),
        What::XorKept(0, [2, 2, 2, 2]),
        Text::of("2026-11-01"),
    );
    assert_eq!(kept, vec![moved.to_text().to_string()]);
}

/// Invariant: I moved every coin keeps one `moved` note on the wallet's plan: a later press replaces the date kept, and the plan's other notes stay.
/// Regression: Each press added a note, so the plan read back the first date and Coins last moved never moved on.
/// Owner: app
#[test]
fn a_later_moved_note_replaces_the_one_kept() {
    use faraday_kernel::vaults::NoteEdit;
    use faraday_keys::vault::Staged;
    let c = test_compute();
    let mut store = OpenVaults::default();
    let id = vault(&mut store);
    let (policy, _) = wallets();
    let record = Record::new(kind::PLAN)
        .with(
            field::PLAN_WALLET,
            policy.to_descriptor_checksummed().as_bytes(),
        )
        .with(field::PLAN_NOTE, b"holder 01020304 Alice");
    assert!(store.insert(id, Staged::Made(record)).is_some());
    for date in ["2026-01-02", "2026-03-04"] {
        assert_eq!(
            plan::edit_notes(&mut store, c, id, &policy, &NoteEdit::Moved(Text::of(date))),
            Ok(Saved::Written)
        );
    }
    let notes: Vec<String> = store
        .records(id)
        .of(kind::PLAN)
        .flat_map(|(_, r)| {
            r.public_all(field::PLAN_NOTE)
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(notes, vec!["holder 01020304 Alice", "moved 2026-03-04"]);
}
