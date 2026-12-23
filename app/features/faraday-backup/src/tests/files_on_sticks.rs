//! The files the plan keeps on sticks (`docs/BACKUP-FLOW.md` §10.2, §17.12): one that is written to
//! no stick stops the plan before the lock, and the others are handed over by name, as the plan
//! asks for them at that moment.

use faraday_app_test::{TestView, changed, nth_ticket, test_compute};
use faraday_bip::keys::Network;
use faraday_kernel::session::{self, Changed, RemoveFile};
use faraday_kernel::{AnyChange, AtLock, FileId, KeyId, StepFlow as _, WalletId};
use faraday_keys::Keys;
use faraday_plan::{
    Answers, At, Item, KeyForm, Medium, Piece, Spot, Tag, What, Writing, form, seeds,
};
use faraday_testkit::test_seeds;
use faraday_text::Text;

use super::handover::{
    lock_and_write, locks, save_into, sealed_description, with, with_a_passphrase,
};
use super::{
    Held, Run, Seen, begun_run, checklist_run, is_done, notice, on, refused, stopped, tell,
    wallet_of,
};
use crate::files::FilesFor;
use crate::tests_plan::{held_of, shelf, wallets};
use crate::{BackUp, From, Out, Own, Refusal};

/// The plan with the key and its wallet in a vault, whose stick keeps `beside` too, and a stick of
/// `alone` at another place.
pub(super) fn plan(beside: &[What], alone: &[What]) -> Answers {
    let secret = |w: &What| (*w, Tag::Secret);
    let spot = |at, holds: Vec<What>| Spot {
        at,
        holds: holds.iter().map(secret).collect(),
    };
    let mut map = vec![
        spot(At::Place(0), Vec::new()),
        spot(At::Stick(0, 0), [&[What::VaultStick(0)], beside].concat()),
        spot(At::Vault(0), vec![What::SeedPassphrase(0), What::Wallet]),
    ];
    if !alone.is_empty() {
        map.push(spot(At::Place(1), Vec::new()));
        map.push(spot(At::Stick(1, 0), alone.to_vec()));
    }
    Answers {
        places: 2,
        map: Some(map),
        ..Answers::default()
    }
}

/// Invariant: A plan that keeps a codex32 string or a Krux code as a file on the stick of files, where nothing writes one, makes no checklist and no Lock and write, and the line names the file; without it, or with it on a place's stick, it makes one.
/// Regression: The plan was locked and written although nothing made such a file, so its stick was empty and the session's keys were gone.
/// Owner: app
#[test]
fn a_plan_with_a_file_on_a_stick_stops_before_the_lock() {
    let held = with_a_passphrase();
    let policy = &held.wallets_ref()[0].policy;
    let written = |form, piece, writing| {
        What::Written(faraday_plan::Written {
            form,
            seed: 0,
            piece,
            writing,
            medium: Medium::File,
        })
    };
    let string = written(KeyForm::Codex32, Piece::Part(29), Writing::Codex32String);
    let krux = What::kef_code(0);
    let begun = |answers: &Answers| {
        let view = with(shelf(policy, answers));
        let cx = on(&view, &held);
        let mut state = begun_run(&cx);
        let locks = state.inner().lock_refusal(&cx.view);
        let drawn = stopped(&state, &cx);
        (drawn, refused(&mut state, &cx, || Own::Checklist), locks)
    };
    let file = |why: &Option<Refusal>| match why {
        Some(Refusal::FileNotWritten(file)) => Some(file.clone()),
        _ => None,
    };
    let among_files = |what| {
        let mut answers = plan(&[], &[]);
        let map = answers.map.as_mut().expect("a map");
        map.push(Spot {
            at: At::Files,
            holds: vec![(what, Tag::Secret)],
        });
        answers
    };
    for answers in [among_files(string), among_files(krux)] {
        let (drawn, pressed, locks) = begun(&answers);
        let named = file(&drawn).expect("the file is named");
        assert!(!named.is_empty());
        assert_eq!(file(&pressed).as_ref(), Some(&named));
        assert_eq!(file(&locks).as_ref(), Some(&named));
    }
    for answers in [plan(&[], &[]), plan(&[krux], &[]), description_on_sticks()] {
        let (drawn, pressed, _) = begun(&answers);
        assert!(drawn.is_none() && pressed.is_none());
    }
}

/// Invariant: Sheets made with another number of keys left off, or public files made for other software or in another form, are not the plan's.
/// Regression: The shares carry the same names whatever is left off, so the names alone read them as the plan's.
/// Owner: app
#[test]
fn files_made_for_other_answers_are_not_the_plans() {
    let name = || Text::of("Savings");
    let shares = |omit| FilesFor::Sheets(name(), omit);
    assert!(shares(Some(1)).serves(&shares(Some(1))));
    assert!(!shares(Some(2)).serves(&shares(Some(1))));
    let public = |software, form| FilesFor::Public(name(), software, form, Vec::new());
    let (first, second) = (
        [true, false, false, false, false],
        [false, true, false, false, false],
    );
    let made = public(first, [true, false]);
    assert!(made.serves(&public(first, [true, false])));
    assert!(!made.serves(&public(second, [true, false])));
    assert!(!made.serves(&public(first, [false, true])));
}

const MADE: [&str; 2] = ["savings-descriptor.txt", "xpub-b2e35a7d.txt"];

/// The checklist of a plan that keeps the description in a vault and as files on the stick of
/// files, with everything done but the public files, which were asked for and put out as [`MADE`].
fn files_listed(held: &mut Held, view: &TestView) -> Run {
    let mut state = checklist_run(&on(view, held));
    let _ = save_into(&mut state, 0, None, &on(view, held));
    let _ = tell(&mut state, &on(view, held), Own::Open(Item::PublicFiles));
    assert!(!is_done(&state, Item::PublicFiles));
    let _ = super::go_on(&mut state, &on(view, held));
    held.put_out(&[(1, MADE[0]), (2, MADE[1])]);
    let listed = Own::FilesListed {
        wallet: WalletId::minted(0),
        item: Item::PublicFiles,
        names: MADE.map(Text::of).into(),
    };
    let _ = tell(&mut state, &on(view, held), listed);
    assert!(is_done(&state, Item::PublicFiles));
    state
}

fn savings() -> (Held, TestView) {
    let (policy, _) = wallets();
    let mut held = held_of(&policy);
    let [first, ..] = test_seeds();
    let keys = held.keys_mut();
    assert!(
        keys.add_words(test_compute(), first.words, "Key", None)
            .is_ok()
    );
    let mut answers = sealed_description();
    if let Some(map) = answers.map.as_mut() {
        map[0].holds.push((What::Seed(0), Tag::Secret));
        map.push(Spot {
            at: At::Files,
            holds: vec![(What::Wallet, Tag::Public)],
        });
    }
    (held, with(shelf(&policy, &answers)))
}

/// Invariant: Lock and write hands over the names of the public files the plan keeps on a stick; once one of them has left the Outbox, no more is handed over, also where it left after the press.
/// Regression: The handover said only that the item was done, so no stick was given the files, and a file gone from the Outbox was missed.
/// Owner: app
#[test]
fn the_public_files_are_handed_over_by_name() {
    let (mut held, view) = savings();
    let mut state = files_listed(&mut held, &view);
    let handed = lock_and_write(&mut state, Ok(()), &on(&view, &held)).expect("handed over");
    let public: Vec<_> = MADE
        .iter()
        .zip(1..)
        .map(|(n, k)| (Text::of(n), [k; 32]))
        .collect();
    assert!(handed.public == public && handed.seed_files.is_empty());
    held.put_out(&[(1, MADE[0])]);
    let cx = on(&view, &held);
    let late = tell(&mut state, &cx, Own::LockAnswered(Ok(())));
    assert!(late.outs.is_empty() && late.notes.len() == 1);
    assert!(matches!(stopped(&state, &cx), Some(Refusal::ItemsLeft)));
}

/// Invariant: The public files' item is done by the files the plan asks for now: it is to do again once the wallet has another name, a file is renamed or replaced, or another key of the wallet is loaded; a key that left asks for nothing.
/// Regression: The names once made did the item for good, so Lock and write went on with the old name's files, another form's under the same name, or without the new key's file.
/// Owner: app
#[test]
fn files_that_are_not_the_plans_any_more_are_to_make_again() {
    type Turn = fn(&mut Held);
    let renamed: Turn = |h| h.rename_wallet("Family");
    let file_renamed: Turn = |h| h.put_out(&[(1, "x.txt"), (2, MADE[1])]);
    let replaced: Turn = |h| h.put_out(&[(3, MADE[0]), (2, MADE[1])]);
    let key_came: Turn = |h| {
        let next = test_seeds()[1];
        let added = h
            .keys_mut()
            .add_words(test_compute(), next.words, "Second", None);
        assert!(added.is_ok());
    };
    let key_left: Turn = |h| h.keys_mut().remove(0);
    for (turn, done) in [
        (renamed, false),
        (file_renamed, false),
        (replaced, false),
        (key_came, false),
        (key_left, true),
    ] {
        let (mut held, view) = savings();
        let mut state = files_listed(&mut held, &view);
        turn(&mut held);
        let _ = notice(&mut state, &on(&view, &held), Changed::Renamed);
        assert_eq!(is_done(&state, Item::PublicFiles), done);
    }
}

/// Invariant: A plan of an older backup that keeps the seeds' words as files asks for a key removed since the backup was begun, by the file's name, at Make the checklist and at Lock and write; loaded again, it is not asked for.
/// Regression: The refusal looked at the keys loaded now and the handover at every key that was here, so the plan was locked and its stick of files could never be written.
/// Owner: app
#[test]
fn a_seeds_file_whose_key_was_removed_stops_the_plan() {
    let (policy, _) = wallets();
    let mut held = held_of(&policy);
    let add = |held: &mut Held, n: usize| {
        let words = test_seeds()[n].words;
        assert!(
            held.keys_mut()
                .add_words(test_compute(), words, "Key", None)
                .is_ok()
        );
    };
    add(&mut held, 0);
    add(&mut held, 1);
    let bare = TestView::device();
    let mut answers = begun_run(&on(&bare, &held)).inner().answers().clone();
    answers.seeds[seeds::FILE] = true;
    answers.map = None;
    let view = with(shelf(&policy, &answers));
    let mut state = begun_run(&on(&view, &held));
    let needs = |state: &Run, held: &Held| {
        let cx = on(&view, held);
        let why = [
            state.inner().checklist_refusal(),
            state.inner().lock_refusal(&cx.view),
        ];
        why.map(|w| matches!(w, Some(Refusal::FileNeedsKey(_))))
    };
    assert_eq!(needs(&state, &held), [false; 2]);
    held.keys_mut().remove(1);
    let gone = Changed::KeyGone(KeyId::minted(1));
    let _ = notice(&mut state, &on(&view, &held), gone);
    assert_eq!(needs(&state, &held), [true; 2]);
    add(&mut held, 1);
    let came = Changed::KeyCame(KeyId::minted(2));
    let _ = notice(&mut state, &on(&view, &held), came);
    assert_eq!(needs(&state, &held), [false; 2]);
}

/// Invariant: A plan with a stick that carries nothing makes no checklist and no Lock and write.
/// Regression: The plan was locked, and past the lock its stick had nothing to write and could not be written.
/// Owner: app
#[test]
fn a_stick_that_carries_nothing_stops_the_plan() {
    let held = with_a_passphrase();
    let mut answers = plan(&[], &[]);
    let view = with(shelf(&held.wallets_ref()[0].policy, &answers));
    let cx = on(&view, &held);
    let mut state = BackUp::new();
    let begin = Own::Begin {
        wallet: WalletId::minted(0),
        from: From::Wallet,
    };
    let _ = state.own(begin, &cx);
    assert!(state.checklist_refusal().is_none());
    if let Some(map) = answers.map.as_mut() {
        map.push(Spot {
            at: At::Stick(1, 0),
            holds: Vec::new(),
        });
    }
    state.set_answers(answers, &cx);
    for why in [state.checklist_refusal(), state.lock_refusal(&cx.view)] {
        assert!(matches!(why, Some(Refusal::EmptyStick)));
    }
}

/// Invariant: A kept plan's Krux code on a stick of its own, of a key that can have none, goes from the plan and its stick with it; the place's next stick, which keeps the vault, takes the first one's number, as after any edit.
/// Regression: The stick stayed on the plan with nothing on it, and past the lock it could never be written.
/// Owner: app
#[test]
fn a_stick_left_with_nothing_leaves_the_plan() {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    // Eighteen words: a Krux code is of 12 or 24.
    let words = format!("{}agent", "abandon ".repeat(17));
    let fp = keys.add_words(c, &words, "Key", None).expect("the key");
    let path = "m/84'/1'/0'".parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &path).expect("its xpub");
    let descriptor = format!("wpkh([{fp}/84h/1h/0h]{xpub}/<0;1>/*)");
    let wallet = wallet_of("Savings", &descriptor, Network::Testnet);
    let held = Held::of(keys, vec![wallet]).with_first_key();
    let mut answers = plan(&[], &[What::kef_code(0)]);
    let vault = (What::VaultStick(0), Tag::Secret);
    if let Some(map) = answers.map.as_mut() {
        map.push(Spot {
            at: At::Stick(1, 1),
            holds: vec![vault],
        });
    }
    let view = with(shelf(&held.wallets_ref()[0].policy, &answers));
    let state = begun_run(&on(&view, &held));
    let map = state.inner().answers().map.clone().unwrap_or_default();
    let sticks: Vec<_> = map
        .iter()
        .filter(|s| matches!(s.at, At::Stick(..)))
        .map(|s| (s.at, s.holds.iter().map(|(w, _)| *w).collect::<Vec<_>>()))
        .collect();
    let on = |p| (At::Stick(p, 0), vec![What::VaultStick(0)]);
    assert_eq!(sticks, [on(0), on(1)]);
}

/// The description as text beside its vault, and as a picture on a stick of its own.
fn description_on_sticks() -> Answers {
    let on = [form::TEXT, form::QR].map(What::WalletFile);
    plan(&on[..1], &on[1..])
}

/// The files the backup asks into the Outbox, by name.
fn puts(told: Seen) -> Vec<String> {
    let put = |c| match changed(c).0 {
        AnyChange::Session(session::Change::PutOutbox(put)) if !put.bytes.expose().is_empty() => {
            put.name.as_str().to_owned()
        }
        _ => panic!("a file into the Outbox"),
    };
    told.changes.into_iter().map(put).collect()
}

/// The files the backup asks out of the Outbox.
fn gone(told: Seen) -> Vec<FileId> {
    let gone = |c| match changed(c).0 {
        AnyChange::Session(session::Change::RemoveFile(RemoveFile(id))) => id,
        _ => panic!("a file out of the Outbox"),
    };
    told.changes.into_iter().map(gone).collect()
}

/// The Outbox's answer to the `n`th file asked, from 1: it is there as file `id`, or refused.
fn answer(n: u32, id: Option<u32>) -> Own {
    let file = id.map(|id| vec![FileId::minted(id)]);
    Own::StickFilesPut(nth_ticket(n), file.ok_or(()))
}

/// Invariant: Lock and write makes the files the plan keeps on sticks at places and hands the backup over, naming each with its SHA-256, only once every one is in the Outbox; pressed again meanwhile it does nothing, and where the backup is begun anew meanwhile nothing is handed over and the files go again.
/// Regression: No such file was made, and the key was gone with the lock; and a second press counted the first one's answers for its own, so it locked with a file missing; and a backup left meanwhile left its files in the Outbox.
/// Owner: app
#[test]
fn lock_and_write_waits_for_every_file_of_a_place() {
    let held = with_a_passphrase();
    let view = with(shelf(
        &held.wallets_ref()[0].policy,
        &description_on_sticks(),
    ));
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let _ = save_into(&mut state, 0, None, &cx);
    let told = locks(&mut state, Ok(()), &cx);
    assert!(told.outs.is_empty(), "nothing is handed over yet");
    let names = ["savings-descriptor.txt", "savings-descriptor.png"];
    assert_eq!(puts(told), names);
    assert!(super::go_on(&mut state, &cx).changes.is_empty());
    let again = tell(&mut state, &cx, Own::LockAnswered(Ok(())));
    assert!(again.changes.is_empty() && again.outs.is_empty());
    assert!(tell(&mut state, &cx, answer(1, Some(1))).outs.is_empty());
    let last = tell(&mut state, &cx, answer(2, Some(2)));
    let Some(Out::LockAndWrite(handed)) = last.outs.into_iter().next() else {
        panic!("handed over")
    };
    let made: Vec<_> = handed.stick_files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(made, names);
    let whats: Vec<_> = handed.stick_files.iter().map(|f| f.what).collect();
    assert_eq!(whats, [form::TEXT, form::QR].map(What::WalletFile));
    assert!(handed.stick_files.iter().all(|f| f.sha.is_some()));

    // The next press's files are out when the backup is begun anew.
    let told = locks(&mut state, Ok(()), &cx);
    assert_eq!(told.changes.len(), 2);
    let begin = Own::Begin {
        wallet: WalletId::minted(0),
        from: From::Wallet,
    };
    let _ = tell(&mut state, &cx, begin);
    let first = tell(&mut state, &cx, answer(3, Some(3)));
    assert!(first.outs.is_empty() && first.changes.is_empty());
    let last = tell(&mut state, &cx, answer(4, Some(4)));
    assert!(last.outs.is_empty() && last.notes.is_empty());
    assert_eq!(gone(last), [3, 4].map(FileId::minted));
}

/// Invariant: Where the wallet goes while a Lock and write puts its files in the Outbox, the files go again as each is answered, nothing is handed over, and the backup then holds nothing a lock would lose.
/// Regression: The files stayed in the Outbox for no backup; or the backup, over, still read as something to lose.
/// Owner: app
#[test]
fn a_wallet_gone_while_its_files_are_put_leaves_nothing() {
    let held = with_a_passphrase();
    let view = with(shelf(
        &held.wallets_ref()[0].policy,
        &description_on_sticks(),
    ));
    let cx = on(&view, &held);
    let mut state = checklist_run(&cx);
    let _ = save_into(&mut state, 0, None, &cx);
    assert_eq!(locks(&mut state, Ok(()), &cx).changes.len(), 2);
    let went = session::Changed::WalletGone(WalletId::minted(0));
    let _ = notice(&mut state, &cx, went);
    assert!(state.holds().any(), "its files are still to go");
    let first = tell(&mut state, &cx, answer(1, Some(1)));
    let last = tell(&mut state, &cx, answer(2, Some(2)));
    assert!(first.outs.is_empty() && last.outs.is_empty());
    assert_eq!(gone(last), [1, 2].map(FileId::minted));
    assert!(!state.holds().any());
}

/// Invariant: Where the Outbox takes one file of a place and not the other, nothing is handed over, the line names the file that was not made, and the one put goes again, but not one that was there before.
/// Regression: The plan would be locked with a file missing that nothing makes past the lock.
/// Owner: app
#[test]
fn a_file_the_outbox_refuses_stops_the_lock() {
    for there in [false, true] {
        let mut held = with_a_passphrase();
        let view = with(shelf(
            &held.wallets_ref()[0].policy,
            &description_on_sticks(),
        ));
        if there {
            held.put_out(&[(1, MADE[0])]);
        }
        let cx = on(&view, &held);
        let mut state = checklist_run(&cx);
        let _ = save_into(&mut state, 0, None, &cx);
        assert_eq!(locks(&mut state, Ok(()), &cx).changes.len(), 2);
        let _ = tell(&mut state, &cx, answer(1, Some(1)));
        let told = tell(&mut state, &cx, answer(2, None));
        assert!(told.outs.is_empty() && told.notes.len() == 1);
        let first = (!there).then(|| FileId::minted(1));
        assert_eq!(gone(told), first.into_iter().collect::<Vec<_>>());
    }
}

/// Invariant: A public file made for the plan's stick of files that is not what a place's stick is to hold under the same name stops the lock before any file is made.
/// Regression: The place's file would take the other's place, and past the lock the stick of files could not be written.
/// Owner: app
#[test]
fn two_files_of_one_name_stop_the_lock() {
    let (mut held, _) = savings();
    let mut answers = description_on_sticks();
    let map = answers.map.as_mut().expect("a map");
    map[2].holds = vec![(What::Seed(0), Tag::Secret), (What::Wallet, Tag::Public)];
    map.push(Spot {
        at: At::Files,
        holds: vec![(What::Wallet, Tag::Public)],
    });
    let view = with(shelf(&held.wallets_ref()[0].policy, &answers));
    // What waits as the description has other bytes.
    let mut state = files_listed(&mut held, &view);
    let told = locks(&mut state, Ok(()), &on(&view, &held));
    assert!(told.changes.is_empty() && told.outs.is_empty());
    assert_eq!(told.notes.len(), 1);
}
