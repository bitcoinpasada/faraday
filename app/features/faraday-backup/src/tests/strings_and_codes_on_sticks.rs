//! A codex32 string's file and a Krux code's files the plan keeps on sticks at places
//! (`docs/BACKUP-FLOW.md` §17.12 item 6).

use faraday_app_test::{changed, nth_ticket, test_compute};
use faraday_kernel::session::{self, Admit, Change, Done, Placed, PlacedPair, PutOutboxPairBeside};
use faraday_kernel::{AnyChange, FileId, StepFlow as _};
use faraday_plan::codex32::C32;
use faraday_plan::{Answers, Item, KeyForm, Medium, Piece, What, Writing};
use faraday_present::wallet_files::ReadBack;
use faraday_text::Text;
use faraday_vault::codex32::{SetFacts, State};

use super::files_on_sticks::plan;
use super::handover::{save_into, with, with_a_passphrase};
use super::plain_on_sticks::{asked, at_the_sticks, hold, locks};
use super::{Held, Pressing, Seen, checklist_run, go_on, on, press_drawn, tell};
use crate::tests_codex32::{A, D, SEED, SHARE_A, SHARE_C, facts_of, held_keeping};
use crate::tests_kef::{asked as session_asked, checking, code, route, sealing};
use crate::tests_plan::shelf;
use crate::{Handover, Out, Own, Refusal, Step};

/// Seed 0's codex32 string at `index` as a file.
fn string(index: usize, writing: Writing) -> What {
    What::Written(faraday_plan::Written {
        form: KeyForm::Codex32,
        seed: 0,
        piece: Piece::Part(index),
        writing,
        medium: Medium::File,
    })
}

/// The plan of a key with no passphrase and its set, with `files` on a stick of their own.
fn strings_plan(files: &[What]) -> Answers {
    let mut answers = plan(&[], files);
    for spot in answers.map.iter_mut().flatten() {
        for (what, _) in &mut spot.holds {
            if *what == What::SeedPassphrase(0) {
                *what = What::Seed(0);
            }
        }
    }
    answers.codex32 = vec![C32::of_set(0, &the_set())];
    answers
}

/// The set's facts: three shares of which any two give the seed.
fn the_set() -> SetFacts {
    facts_of(&b"acd".map(|at| (at, State::Made)))
}

/// The key of the set, the session holding shares A and C and not D.
fn two_shares_here() -> Held {
    held_keeping(SEED, the_set(), &[SHARE_A, SHARE_C]).with_first_key()
}

/// What Lock and write handed over.
fn handed(told: Seen) -> Box<Handover> {
    match told.outs.into_iter().next() {
        Some(Out::LockAndWrite(handover)) => handover,
        _ => panic!("handed over"),
    }
}

/// Invariant: A codex32 string on a place's stick, as text and as its Codex32QR, goes out from the key's own string, each file under a hold of its own, and the picture is to read back as that string.
/// Regression: Nothing made such a file, so the plan could not be locked at all.
/// Owner: app
#[test]
fn a_string_goes_out_under_its_own_hold() {
    let held = two_shares_here();
    let files = [Writing::Codex32String, Writing::Codex32Qr].map(|w| string(A, w));
    let view = with(shelf(&held.wallets_ref()[0].policy, &strings_plan(&files)));
    let cx = on(&view, &held);
    let mut state = at_the_sticks(&view, &held);
    let key = held.keys_ref().all().next().expect("a key");
    let fp = key.fingerprint.to_string().to_lowercase();
    let names = [
        format!("codex32-{fp}-a.txt"),
        format!("codex32qr-{fp}-a.png"),
    ];
    assert!(!locks(go_on(&mut state, &cx)));
    assert_eq!(asked(&state).as_ref(), Some(&names[0]));
    assert!(!locks(hold(&mut state, &view, &held)));
    assert_eq!(asked(&state).as_ref(), Some(&names[1]));
    assert!(locks(hold(&mut state, &view, &held)));

    let told = tell(&mut state, &cx, Own::LockAnswered(Ok(())));
    let puts = told.changes.into_iter().map(|c| match changed(c).0 {
        AnyChange::Session(session::Change::PutOutbox(put)) => put,
        _ => panic!("a file into the Outbox"),
    });
    let puts: Vec<_> = puts.collect();
    let made: Vec<_> = puts.iter().map(|p| p.name.as_str().to_owned()).collect();
    assert_eq!(made, names);
    assert!(puts.iter().all(|p| matches!(p.admit, Admit::Held(_))));
    assert!(puts[0].bytes.expose()[..] == *format!("{SHARE_A}\n").as_bytes());
    let answer = |n| Own::StickFilesPut(nth_ticket(n), Ok(vec![FileId::minted(n)]));
    let _ = tell(&mut state, &cx, answer(1));
    let handover = handed(tell(&mut state, &cx, answer(2)));
    let [text, picture] = handover.stick_files.as_slice() else {
        panic!("two files")
    };
    assert!(text.sha.is_none() && text.reads.is_none() && picture.sha.is_none());
    let reads = ReadBack::Codex32(Text::of(&key.fingerprint.to_string()), b'a');
    assert_eq!(picture.reads, Some(reads));
}

/// Invariant: A codex32 string the plan keeps on a stick and this session does not hold stops Lock and write, by its share and its set, before any hold is asked.
/// Regression: The person held for the first file, and then the lock was refused; or it was locked with the string on no stick.
/// Owner: app
#[test]
fn a_string_that_is_not_here_stops_lock_and_write() {
    let held = two_shares_here();
    let files = [A, D].map(|at| string(at, Writing::Codex32String));
    let view = with(shelf(&held.wallets_ref()[0].policy, &strings_plan(&files)));
    let cx = on(&view, &held);
    let mut state = at_the_sticks(&view, &held);
    let why = state.inner().lock_refusal(&cx.view);
    let Some(Refusal::StringNotHere(share, set)) = why else {
        panic!("a string is missing")
    };
    assert_eq!((share.as_str(), set.as_str()), ("D", "name"));
    let told = go_on(&mut state, &cx);
    assert!(told.changes.is_empty() && told.outs.is_empty());
    assert!(asked(&state).is_none());
}

/// Invariant: A Krux code on a place's stick is the one its item made, picture and file: handed over by the names the Outbox has them under; put there again where neither is, and handed over by the names it gives them then; and a file of another code under its name stops the lock and is not replaced. Its picture is to read back as its file.
/// Regression: Nothing gave the code's files to a stick, so the plan could not be locked at all; or the newest file of the name went to the stick, whatever it was.
/// Owner: app
#[test]
fn a_krux_code_is_the_one_its_item_made() {
    let mut held = with_a_passphrase();
    let policy = &held.wallets_ref()[0].policy;
    let view = with(shelf(policy, &plan(&[], &[What::kef_code(0)])));
    let (mut state, png, kef) = {
        let cx = on(&view, &held);
        let mut state = checklist_run(&cx);
        let _ = save_into(&mut state, 0, None, &cx);
        let _ = tell(&mut state, &cx, Own::Open(Item::KefCode(0)));
        assert_eq!(state.inner().at(), Step::Item(Item::KefCode(0)));
        let (_, answer) = sealing(&mut state, &cx);
        let sealed = route(&mut state, &cx, answer(Done::SealKef(Ok(code()))));
        let (Change::PutOutboxPairBeside(put), _) = session_asked(sealed) else {
            panic!("the code's pair is put in the Outbox")
        };
        checking(&mut state, &cx, "correct horse");
        let on_it = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
        let (_, answer) = session_asked(on_it);
        let _ = route(&mut state, &cx, answer(Done::CheckKef(Ok(true))));
        let _ = tell(&mut state, &cx, Own::Next(Item::Envelopes));
        let _ = tell(&mut state, &cx, Own::Open(Item::Sticks));
        (state, put.png.expect("its picture"), put.file)
    };
    let sha = |bytes: &[u8]| faraday_crypto::sha256_whole(test_compute(), bytes);
    let shas = [sha(png.1.expose()), sha(kef.1.expose())];
    let text = faraday_codec::kef::base43_encode(&code());
    let reads = [Some(ReadBack::Codes(sha(text.as_bytes()))), None];
    let own = [png.0.as_str(), kef.0.as_str()];
    let is = |handover: &Handover, names: [&str; 2]| {
        let files = handover.stick_files.iter();
        let files = files.map(|f| (f.name.as_str(), f.sha, f.reads.clone()));
        let want = names.into_iter().zip(shas).zip(reads.clone());
        files.eq(want.map(|((name, sha), reads)| (name, Some(sha), reads)))
    };
    let lock = || Own::LockAnswered(Ok(()));

    // Another code's file has its name.
    held.put_out_as(&[(9, own[1], [5; 32])]);
    let told = tell(&mut state, &on(&view, &held), lock());
    assert!(told.changes.is_empty() && told.outs.is_empty() && told.notes.len() == 1);

    // Neither is there: they go in again.
    held.put_out(&[]);
    let mut told = tell(&mut state, &on(&view, &held), lock());
    assert!(told.outs.is_empty() && told.changes.len() == 1);
    let put = changed(told.changes.remove(0)).0;
    let AnyChange::Session(Change::PutOutboxPairBeside(put)) = put else {
        panic!("the pair into the Outbox")
    };
    let PutOutboxPairBeside { png, file, .. } = put;
    let again = png.map(|(name, bytes)| (name, sha(bytes.expose())));
    assert_eq!(again, Some((Text::of(own[0]), shas[0])));
    assert_eq!((file.0.as_str(), sha(file.1.expose())), (own[1], shas[1]));
    // The Outbox gives them other names, beside a file of the name in Files.
    let given = ["code-3.png", "code-3.kef"];
    let [png, file] = [(1, given[0]), (2, given[1])].map(|(n, name)| Placed {
        file: FileId::minted(n),
        name: Text::of(name),
    });
    let png = Some(png);
    let answer = Own::StickPairPut(nth_ticket(1), Ok(PlacedPair { png, file }));
    let handover = handed(tell(&mut state, &on(&view, &held), answer));
    assert!(is(&handover, given));

    // Both are there, under the names the Outbox gave them beside others.
    held.put_out_as(&[
        (3, own[1], [5; 32]),
        (4, "code-2.png", shas[0]),
        (5, "code-2.kef", shas[1]),
    ]);
    let told = tell(&mut state, &on(&view, &held), lock());
    assert!(told.changes.is_empty(), "nothing is put again");
    assert!(is(&handed(told), ["code-2.png", "code-2.kef"]));
}
