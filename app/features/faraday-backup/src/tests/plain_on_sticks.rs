//! **Save without encryption?** for a seed's files the plan keeps on sticks at places
//! (`docs/BACKUP-FLOW.md` §17.12 item 6): each is made only under a hold of its own, asked at the drop
//! or at Lock and write.

use faraday_app_test::{TestView, changed, hold_done, nth_ticket, test_compute};
use faraday_kernel::session::{self, Admit, Changed};
use faraday_kernel::vaults::{Change, LockRefused};
use faraday_kernel::{AnyChange, AtLock, FileId, KeyId, WalletId};
use faraday_plan::{Answers, At, Item, KeyForm, Medium, Piece, What, Writing};
use faraday_port::bytes::Bytes;
use faraday_strings::{EN, fill};

use super::files_on_sticks::plan;
use super::handover::{save_into, with, with_a_passphrase};
use super::{Held, Run, Seen, begun_run, checklist_run, go_on, notice, on, tell};
use crate::board::{BoardPress, Chip, Thing, Zone};
use crate::tests_plan::shelf;
use crate::{From, Out, Own, PlainPress};

fn seed_file(writing: Writing) -> What {
    What::Written(faraday_plan::Written {
        form: KeyForm::Words,
        seed: 0,
        piece: Piece::Whole,
        writing,
        medium: Medium::File,
    })
}

fn kept(held: &Held, answers: &Answers) -> TestView {
    with(shelf(&held.wallets_ref()[0].policy, answers))
}

/// The SeedQR beside the vault, and the words and the passphrase on a stick of their own.
fn three_files() -> Answers {
    let alone = [seed_file(Writing::Words), What::PassphraseFile(0)];
    plan(&[seed_file(Writing::SeedQr)], &alone)
}

/// Their names, in the plan's order.
fn names(held: &Held) -> [String; 3] {
    let key = held.keys_ref().all().next().expect("a key");
    let fp = key.fingerprint.to_string().to_lowercase();
    [
        format!("seedqr-{fp}.png"),
        format!("seed-{fp}.txt"),
        format!("passphrase-{fp}.txt"),
    ]
}

/// The SeedQR of `seed`'s words as a picture titled with its fingerprint `fp`, and saying of how many
/// words it is and that they are secret (`main`'s `seedqr_picture`).
fn titled_seedqr(seed: &str, fp: &str) -> Bytes {
    let c = test_compute();
    let words = faraday_keys::words::parse(c, faraday_bip::bip39::Language::English, seed);
    let words = words.expect("the seed's words");
    let code = faraday_codec::seedqr::encode_seedqr(c, &words).expect("a SeedQR");
    let title = fill(EN.secrets_seed, &[fp]);
    let line = fill(EN.secrets_words_secret, &[&words.word_count().to_string()]);
    faraday_organisms::labelled_png(c, &code, &title, &[&line])
}

/// The file the sheet asks for, while it does.
pub(super) fn asked(state: &Run) -> Option<String> {
    let ask = state.inner().plain_asked()?;
    Some(ask.name.as_str().to_owned())
}

/// The sheet's hold, held to its end.
pub(super) fn hold(state: &mut Run, view: &TestView, held: &Held) -> Seen {
    let lent = hold_done();
    let mut cx = view.ctx_holding(&lent);
    let session = on(view, held);
    cx.view = session.view;
    tell(state, &cx, Own::Plain(PlainPress::Hold))
}

/// The checklist with everything done but Write to sticks, which is open.
pub(super) fn at_the_sticks(view: &TestView, held: &Held) -> Run {
    let cx = on(view, held);
    let mut state = checklist_run(&cx);
    let _ = save_into(&mut state, 0, None, &cx);
    let _ = tell(&mut state, &cx, Own::Next(Item::Envelopes));
    let _ = tell(&mut state, &cx, Own::Open(Item::Sticks));
    state
}

/// Whether the vaults are asked to lock, and nothing else.
pub(super) fn locks(told: Seen) -> bool {
    let mut changes: Vec<_> = told.changes.into_iter().map(|c| changed(c).0).collect();
    match changes.pop() {
        None => false,
        Some(AnyChange::Vaults(Change::BackupLock(_))) => {
            assert!(changes.is_empty());
            true
        }
        Some(_) => panic!("only the vaults are asked"),
    }
}

/// Invariant: Lock and write asks for a hold for each seed's file the plan keeps on a stick, one file at a time and by its name; nothing is asked of the vaults or put in the Outbox before the last, Cancel stops it with the plan as it was, and a press that no hold sent lets nothing go on. Each file then goes out under its own hold, with what its name says, and no hash of it is handed over.
/// Regression: A plan a vault kept had its seed's words written unencrypted with nobody asked; or one hold let every file out.
/// Owner: app
#[test]
fn lock_and_write_asks_for_each_seeds_file() {
    let held = with_a_passphrase();
    let view = kept(&held, &three_files());
    let cx = on(&view, &held);
    let mut state = at_the_sticks(&view, &held);
    let [qr, words, passphrase] = names(&held);
    let before = state.inner().answers().clone();
    let cancel = || Own::Plain(PlainPress::Cancel);

    assert!(!locks(go_on(&mut state, &cx)));
    assert_eq!(asked(&state).as_ref(), Some(&qr));
    assert!(!locks(tell(&mut state, &cx, Own::Plain(PlainPress::Hold))));
    assert_eq!(asked(&state).as_ref(), Some(&qr), "no hold was held");
    assert!(!locks(hold(&mut state, &view, &held)));
    assert_eq!(asked(&state).as_ref(), Some(&words));
    // Cancel at the second makes neither.
    let told = tell(&mut state, &cx, cancel());
    assert!(told.changes.is_empty() && told.outs.is_empty());
    assert!(asked(&state).is_none() && *state.inner().answers() == before);

    // The first was held for: it is not asked for again.
    assert!(!locks(go_on(&mut state, &cx)));
    assert_eq!(asked(&state).as_ref(), Some(&words));
    assert!(!locks(hold(&mut state, &view, &held)));
    assert_eq!(asked(&state).as_ref(), Some(&passphrase));
    assert!(locks(hold(&mut state, &view, &held)));
    assert!(asked(&state).is_none());

    let told = tell(&mut state, &cx, Own::LockAnswered(Ok(())));
    assert!(told.outs.is_empty());
    let puts = told.changes.into_iter().map(|c| match changed(c).0 {
        AnyChange::Session(session::Change::PutOutbox(put)) => put,
        _ => panic!("a file into the Outbox"),
    });
    let puts: Vec<_> = puts.collect();
    let made: Vec<_> = puts.iter().map(|p| p.name.as_str().to_owned()).collect();
    assert_eq!(made, [qr.clone(), words, passphrase]);
    for (i, put) in puts.iter().enumerate() {
        let covers = |bytes: &[u8]| match &put.admit {
            Admit::Held(held) => held.covers(&faraday_crypto::sha256_whole(test_compute(), bytes)),
            _ => false,
        };
        assert!(covers(put.bytes.expose()), "{i}: held for");
        let others = puts.iter().enumerate().filter(|(k, _)| *k != i);
        for (_, other) in others {
            assert!(!covers(other.bytes.expose()), "{i}: one hold, one file");
        }
    }
    let seed = faraday_testkit::test_seeds()[0].words;
    let line = |text: &str| format!("{text}\n").into_bytes();
    let fp = qr.trim_start_matches("seedqr-").trim_end_matches(".png");
    let titled = titled_seedqr(seed, fp);
    assert!(puts[0].bytes.expose()[..] == titled.expose()[..], "titled");
    assert!(puts[1].bytes.expose()[..] == line(seed)[..]);
    assert!(puts[2].bytes.expose()[..] == line("a passphrase")[..]);

    let mut last = None;
    for n in 1..=3 {
        assert!(last.is_none(), "handed over at the last");
        let put = Own::StickFilesPut(nth_ticket(n), Ok(vec![FileId::minted(n)]));
        last = tell(&mut state, &cx, put).outs.into_iter().next();
    }
    let Some(Out::LockAndWrite(handed)) = last else {
        panic!("handed over")
    };
    assert_eq!(handed.stick_files.len(), 3);
    assert!(handed.stick_files.iter().all(|f| f.sha.is_none()));
}

const SEED: Thing = Thing::Seed(0);

/// The board of the kept plan of `held`, opened for changes, with the seed's words taken off the
/// second place's stick.
fn words_off(view: &TestView, held: &Held) -> Run {
    let cx = on(view, held);
    let mut state = begun_run(&cx);
    let off = BoardPress::Off(Zone::Files(1, 0), SEED);
    for p in [BoardPress::Customize, off] {
        let _ = tell(&mut state, &cx, Own::Board(p));
    }
    assert!(asked(&state).is_none());
    state
}

/// The seed dropped on a new stick at the second place.
fn drop_it(state: &mut Run, view: &TestView, held: &Held) {
    let cx = on(view, held);
    for p in [
        BoardPress::Chip(Chip::List(SEED)),
        BoardPress::Zone(Zone::NewStick(1)),
    ] {
        let _ = tell(state, &cx, Own::Board(p));
    }
}

/// How many holds are asked for, one after the other, each held.
fn holds(state: &mut Run, view: &TestView, held: &Held) -> usize {
    let mut n = 0;
    while asked(state).is_some() {
        assert!(!locks(hold(state, view, held)));
        n += 1;
        assert!(n < 5, "it ends");
    }
    n
}

/// Invariant: A seed's words dropped on a stick ask for their hold at once; Cancel puts the plan back as it was before the drop, with no edit of it left to save; held for, Lock and write does not ask again, and taken off and dropped again they do.
/// Regression: The words stayed on the plan after Cancel; or a hold once held let the file out ever after.
/// Owner: app
#[test]
fn a_drop_on_a_stick_asks_and_cancel_undoes_it() {
    let held = with_a_passphrase();
    let view = kept(&held, &plan(&[], &[seed_file(Writing::Words)]));
    let cx = on(&view, &held);
    let mut state = words_off(&view, &held);
    let was = |state: &Run| {
        let flow = state.inner();
        (flow.answers().clone(), flow.edits().len(), flow.added())
    };
    let before = was(&state);
    drop_it(&mut state, &view, &held);
    assert!(asked(&state).is_some() && was(&state) != before);
    let _ = tell(&mut state, &cx, Own::Plain(PlainPress::Cancel));
    assert!(asked(&state).is_none() && was(&state) == before);

    drop_it(&mut state, &view, &held);
    let each = holds(&mut state, &view, &held);
    assert!(each > 0);
    let off = BoardPress::Off(Zone::Files(1, 0), SEED);
    let _ = tell(&mut state, &cx, Own::Board(off));
    drop_it(&mut state, &view, &held);
    assert_eq!(holds(&mut state, &view, &held), each, "asked again");

    let _ = go_on(&mut state, &cx);
    let _ = save_into(&mut state, 0, None, &cx);
    let _ = tell(&mut state, &cx, Own::Next(Item::Envelopes));
    let _ = tell(&mut state, &cx, Own::Open(Item::Sticks));
    assert!(locks(go_on(&mut state, &cx)), "held for at the drop");
}

/// Invariant: A hold held for a seed's file stays over a Lock and write the vaults refuse, and goes once its key is unloaded, once the backup is begun anew and at a lock: the file asks for it again.
/// Regression: A hold outlived the key or the backup it was held in, and let a file out that nobody had just said yes to.
/// Owner: app
#[test]
fn a_hold_goes_with_its_key_its_backup_and_a_lock() {
    type Turn = fn(&mut Run, &TestView, &mut Held);
    let stays: Turn = |_, _, _| {};
    let key: Turn = |state, view, held| {
        held.keys_mut().remove(0);
        let gone = Changed::KeyGone(KeyId::minted(0));
        let _ = notice(state, &on(view, held), gone);
        let words = faraday_testkit::test_seeds()[0].words;
        let keys = held.keys_mut();
        let back = keys.add_words_with(test_compute(), words, "a passphrase", "Key", None);
        assert!(back.is_ok());
        let came = Changed::KeyCame(KeyId::minted(1));
        let _ = notice(state, &on(view, held), came);
    };
    let anew: Turn = |state, view, held| {
        let begin = Own::Begin {
            wallet: WalletId::minted(0),
            from: From::Wallet,
        };
        let _ = tell(state, &on(view, held), begin);
    };
    let lock: Turn = |state, _, _| state.at_lock();
    for (turn, left) in [(stays, 1), (key, 0), (anew, 0), (lock, 0)] {
        let mut held = with_a_passphrase();
        let view = kept(&held, &plan(&[], &[seed_file(Writing::Words)]));
        let mut state = at_the_sticks(&view, &held);
        assert!(!locks(go_on(&mut state, &on(&view, &held))));
        assert!(locks(hold(&mut state, &view, &held)));
        let refused = Own::LockAnswered(Err(LockRefused::NotOpen(0)));
        let _ = tell(&mut state, &on(&view, &held), refused);
        assert_eq!(state.inner().plain_held_count(), 1);
        turn(&mut state, &view, &mut held);
        assert_eq!(state.inner().plain_held_count(), left);
    }
}

/// Invariant: A plan that keeps a seed's words as a file on a stick at a place is not locked while the seed's key is not loaded, and the line names the file.
/// Regression: The words of a key that is not here cannot be made, and past the lock its stick could never be written.
/// Owner: app
#[test]
fn a_seeds_file_at_a_place_needs_its_key() {
    let mut held = with_a_passphrase();
    let view = kept(&held, &plan(&[], &[seed_file(Writing::Words)]));
    let mut state = at_the_sticks(&view, &held);
    assert!(!locks(go_on(&mut state, &on(&view, &held))));
    assert!(asked(&state).is_some());
    held.keys_mut().remove(0);
    let gone = Changed::KeyGone(KeyId::minted(0));
    let _ = notice(&mut state, &on(&view, &held), gone);
    assert!(
        asked(&state).is_none(),
        "nothing is asked of a key that left"
    );
    let cx = on(&view, &held);
    let why = state.inner().lock_refusal(&cx.view);
    assert!(matches!(why, Some(crate::Refusal::FileNeedsKey(f)) if !f.is_empty()));
    assert!(matches!(
        state.inner().answers().map.iter().flatten().find(|s| s.at == At::Stick(1, 0)),
        Some(spot) if !spot.holds.is_empty()
    ));
}
