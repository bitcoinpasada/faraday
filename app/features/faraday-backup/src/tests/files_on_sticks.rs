//! The files the plan keeps on sticks (`docs/BACKUP-FLOW.md` §10.2, §17.12): one that is written to
//! no stick stops the plan before the lock, and the others are handed over by name, as the plan
//! asks for them at that moment.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::WalletId;
use faraday_kernel::session::Changed;
use faraday_plan::{Answers, At, Item, KeyForm, Medium, Piece, Spot, Tag, What, Writing};
use faraday_testkit::test_seeds;
use faraday_text::Text;

use super::handover::{lock_and_write, save_into, sealed_description, with, with_a_passphrase};
use super::{Held, Run, begun_run, checklist_run, is_done, notice, on, refused, stopped, tell};
use crate::files::FilesFor;
use crate::tests_plan::{held_of, shelf, wallets};
use crate::{Own, Refusal};

/// The plan with the key and its wallet in a vault, whose stick keeps `beside` too, and a stick of
/// `alone` at another place.
fn plan(beside: &[What], alone: &[What]) -> Answers {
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

/// Invariant: A plan that keeps a codex32 string, seed words, a passphrase or the description as a file on a stick, alone or beside a vault, makes no checklist and no Lock and write, and the line names the file; without the file it makes one.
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
    let words = written(KeyForm::Words, Piece::Whole, Writing::Words);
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
    for answers in [
        plan(&[], &[string]),
        plan(&[], &[words]),
        plan(&[], &[What::PassphraseFile(0)]),
        plan(&[What::WalletFile(1)], &[]),
    ] {
        let (drawn, pressed, locks) = begun(&answers);
        let named = file(&drawn).expect("the file is named");
        assert!(!named.is_empty());
        assert_eq!(file(&pressed).as_ref(), Some(&named));
        assert_eq!(file(&locks).as_ref(), Some(&named));
    }
    let (drawn, pressed, _) = begun(&plan(&[], &[]));
    assert!(drawn.is_none() && pressed.is_none());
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
    assert!(handed.public == MADE.map(Text::of) && handed.seed_files.is_empty());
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
