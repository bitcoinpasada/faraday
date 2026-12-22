//! Unlock: what refuses it and in which order, that the passphrase checked is the passphrase
//! used, what a lock or a page left wipes, and what a stale answer does. A try is driven as the
//! runtime drives it: the press, each answer it asked for, the job.
//!
//! A test that opens a vault runs Argon2id at Light's memory, the least a vault is written with,
//! so it takes longer than a unit test's tenth of a second.

use faraday_app_test::{Seen, TestView, answer, changed, seen, test_compute, work};
use faraday_crypto::Zeroizing;
use faraday_kernel::feature::{UnlockAnswer, UnlockWhy};
use faraday_kernel::session::FileKind;
use faraday_kernel::shared::{AnyChange, Done, session};
use faraday_kernel::{AtLock, Feature, FileId, Job, Notice, route};
use faraday_keys::UnlockParts;
use faraday_keys::job::StretchJob;
use faraday_keys::vault::SEAL_RANDOM_LEN;
use faraday_port::ask::Answer;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Cost;

use crate::need::{LIGHT_MIB, refusal};
use crate::problem::Problem;
use crate::{Import, Msg, Older, Open, Out, Press, State, VaultUnlock};

/// The key file `k.key` of the view's Inbox, by the handle the test support gives it.
fn key_id() -> FileId {
    FileId::minted(100)
}

/// The vault `a.vault` of the view's Inbox.
fn vault_id() -> FileId {
    FileId::minted(103)
}

/// The vault `b.vault` of the view's Inbox.
fn other_id() -> FileId {
    FileId::minted(104)
}

/// The key file's bytes: a 32-byte key.
const KEY_BYTES: [u8; 32] = [7; 32];
/// Memory enough for every step, MiB.
const PLENTY: Option<u32> = Some(4096);

/// A Light vault under "abc", and under the key file `KEY_BYTES` where `keyed`.
fn vault_file(keyed: bool) -> Vec<u8> {
    let key = keyed.then_some(&KEY_BYTES[..]);
    StretchJob::make(
        [7; 16],
        Text::of("t"),
        Cost {
            memory_kib: LIGHT_MIB * 1024,
            passes: 1,
            lanes: faraday_vault::file::LANES,
        },
        SecretText::of("abc"),
        Zeroizing::new([9; SEAL_RANDOM_LEN]),
        None,
    )
    .keyed(UnlockParts::read(key).expect("a 32-byte key file"))
    .run(test_compute())
    .into_made()
    .expect("a vault is made")
}

fn ready_view() -> TestView {
    TestView::device()
        .with_selftest_passed()
        .with_outbox_named("out.key")
        .with_inbox_file("k.key", FileKind::Other)
        .with_inbox_file("k.bin", FileKind::Other)
        .with_inbox_file("other.bin", FileKind::Other)
        .with_inbox_file("a.vault", FileKind::Vault)
        .with_inbox_file("b.vault", FileKind::Vault)
}

/// The view with a stick in.
fn stick_view() -> TestView {
    ready_view().with_sticks(vec![faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(Text::of("s")),
        label: Text::of("s"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }])
}

fn send(state: &mut State, view: &TestView, msg: impl Into<Msg>) -> Seen<Msg, Out> {
    seen(route::<VaultUnlock>(state, msg.into(), &view.ctx()))
}

fn told(state: &mut State, view: &TestView, notice: &Notice<'_>) -> Seen<Msg, Out> {
    seen(VaultUnlock::notice(state, notice, &view.ctx()))
}

fn type_in(state: &mut State, view: &TestView, text: &str) {
    for c in text.chars() {
        drop(send(state, view, Msg::Key(Key::Char(c))));
    }
}

/// The vault `file` as the vault area hands it over; `made` with its key file's key, or not.
fn open(file: FileId, made: bool, parts: Option<[u8; 32]>) -> Msg {
    Msg::Open(Open {
        file,
        name: Text::of("a.kdbx"),
        made,
        parts: parts.and_then(|b| UnlockParts::read(Some(&b)).ok()),
        waits: false,
    })
}

/// Unlock with `a.vault` picked from the list and `passphrase` typed.
fn picked(view: &TestView, passphrase: &str) -> State {
    let mut state = State::new();
    drop(send(&mut state, view, open(vault_id(), false, None)));
    type_in(&mut state, view, passphrase);
    state
}

/// `a.vault` as the boot import brings it, with the passphrase typed on the import's page.
fn brought_in(passphrase: &str) -> Msg {
    Msg::Import(Box::new(Import {
        open: Open {
            file: vault_id(),
            name: Text::of("a-2.kdbx"),
            made: false,
            parts: None,
            waits: false,
        },
        passphrase: SecretText::of(passphrase),
    }))
}

/// What the try asked for in `fx`, answered: the free memory `free`, the vault's bytes `file` and
/// the key file's `KEY_BYTES`.
fn next(
    state: &mut State,
    view: &TestView,
    mut fx: Seen<Msg, Out>,
    file: &[u8],
    free: Option<u32>,
) -> Seen<Msg, Out> {
    let msg = match (fx.asks.pop(), fx.changes.pop()) {
        (Some(ask), None) => answer(ask, Answer::Memory(free)),
        (None, Some(change)) => read(change, |id| {
            Ok(if id == key_id() {
                KEY_BYTES.to_vec()
            } else {
                file.to_vec()
            })
        }),
        _ => panic!("one thing is asked at each step"),
    };
    send(state, view, msg)
}

/// A file of Files asked for, answered with what `bytes` gives for its handle.
fn read(
    change: faraday_kernel::ChangeFor<Msg>,
    bytes: impl Fn(FileId) -> Result<Vec<u8>, faraday_keys::Refusal>,
) -> Msg {
    let (any, reply) = changed(change);
    let AnyChange::Session(session::Change::TakeFile(take)) = any else {
        panic!("only files are read")
    };
    let got = bytes(take.0).map(Bytes::new);
    reply(Done::Session(session::Done::TakeFile(got))).0
}

/// Every answer from `fx` on, up to the job it starts.
fn to_job(state: &mut State, view: &TestView, mut fx: Seen<Msg, Out>, file: &[u8]) -> Job<Msg> {
    loop {
        if let Some(job) = fx.jobs.pop() {
            return job;
        }
        fx = next(state, view, fx, file, PLENTY);
    }
}

/// Unlock pressed and answered up to its job.
fn job_of(state: &mut State, view: &TestView, file: &[u8]) -> Job<Msg> {
    let fx = send(state, view, Press::Unlock);
    to_job(state, view, fx, file)
}

/// The job run and its answer sent back.
fn finish(state: &mut State, view: &TestView, job: Job<Msg>) -> Seen<Msg, Out> {
    send(state, view, work(job).1)
}

/// The file whose opened vault is handed up in `fx`, if one is.
fn handed_up(fx: &Seen<Msg, Out>) -> Option<&crate::Opened> {
    fx.outs.iter().find_map(|o| match o {
        Out::Opened(opened) => Some(&**opened),
        _ => None,
    })
}

/// What the import is told in `fx` of its try of `a.vault`.
fn told_import(fx: &Seen<Msg, Out>) -> Option<&UnlockAnswer> {
    fx.outs.iter().find_map(|o| match o {
        Out::NotOpened(file, why) if *file == vault_id() => Some(why),
        _ => None,
    })
}

/// Whether the copy of the passphrase or anything the press read is held.
fn holds_a_try(state: &State) -> bool {
    state.pending.phrase.is_some() || AtLock::holds(&state.held).typed
}

/// Invariant: Unlock refuses in `main`'s order: a stick or a self-test not passed first, then an empty passphrase.
/// Regression: an empty passphrase was worded while a stick was in the way, or a try started before the self-test passed.
/// Owner: app
#[test]
fn unlock_refuses_in_main_s_order() {
    let view = ready_view();
    let mut state = picked(&view, "");
    let untested = TestView::device();
    for (view, first) in [(&untested, true), (&view, false)] {
        let fx = send(&mut state, view, Press::Unlock);
        let fx = next(&mut state, view, fx, &[], PLENTY);
        assert!(fx.changes.is_empty() && fx.jobs.is_empty());
        assert!(matches!(
            (&state.problem, first),
            (Some(Problem::RemoveFirst), true) | (Some(Problem::TypeThePassphrase), false)
        ));
        assert!(!state.busy());
    }
}

/// Invariant: this computer unlocks a vault only where its free memory holds what the unlock needs, and a computer that does not say unlocks only Light's.
/// Regression: a vault over the free memory was started, or one over Light on a computer that gives no figure.
/// Owner: app
#[test]
fn memory_is_checked_against_what_is_free() {
    // 64 MiB, a small file: 64 + 0 + 100.
    assert!(refusal(Some(164), 64, 1000).is_none());
    assert!(matches!(
        refusal(Some(163), 64, 1000),
        Some(Problem::Memory {
            need: 164,
            free: 163
        })
    ));
    assert!(refusal(None, 64, 1000).is_none());
    assert!(matches!(
        refusal(None, 128, 1000),
        Some(Problem::MemoryUnknown { memory: 128 })
    ));
}

/// Invariant: the passphrase checked is the passphrase used: a key typed after the press, at any step before the job, changes neither the field nor what the vault is opened with.
/// Regression: a passphrase typed between the checks and the job was the one opened with.
/// Owner: app
#[test]
fn the_passphrase_checked_is_the_passphrase_used() {
    let (view, file) = (ready_view(), vault_file(false));
    let mut state = picked(&view, "abc");
    let mut fx = send(&mut state, &view, Press::Unlock);
    let job = loop {
        for key in [Key::Char('x'), Key::Backspace, Key::Backspace, Key::Enter] {
            let typed = send(&mut state, &view, Msg::Key(key));
            assert!(typed.asks.is_empty() && typed.changes.is_empty());
        }
        if let Some(job) = fx.jobs.pop() {
            break job;
        }
        fx = next(&mut state, &view, fx, &file, PLENTY);
    };
    assert_eq!(state.pass.secret().as_str(), "abc");
    assert!(handed_up(&finish(&mut state, &view, job)).is_some());
}

/// Invariant: a try that stops before its job says why, naming the key file where it is the key file's fault, starts nothing and keeps nothing it read nor its copy of the passphrase; the passphrase typed and the vault picked stay for another try.
/// Regression: a key file refused left the passphrase's copy or the vault's bytes held, or the unlock ended with no word when the key file could not be read (main c5bcd5b03).
/// Owner: app
#[test]
fn a_try_that_stops_says_why_and_holds_nothing() {
    let (view, file) = (ready_view(), vault_file(false));
    type Why = fn(&Problem) -> bool;
    let gone = || Err(faraday_keys::Refusal::Unfinished);
    let cases: [(bool, bool, Why); 3] = [
        (false, true, |p| matches!(p, Problem::VaultGone)),
        (
            true,
            false,
            |p| matches!(p, Problem::KeyGone(name) if name.as_str() == "k.key"),
        ),
        (true, true, |p| {
            matches!(
                p,
                Problem::KeyFile(faraday_vault::kdbx::keyfile::KeyFileError::Empty, name)
                    if name.as_str() == "k.key"
            )
        }),
    ];
    for (vault_there, key_there, why) in cases {
        let mut state = picked(&view, "abc");
        drop(send(
            &mut state,
            &view,
            Press::KeyPick(key_id(), Text::of("k.key")),
        ));
        let mut fx = send(&mut state, &view, Press::Unlock);
        loop {
            if let Some(ask) = fx.asks.pop() {
                fx = send(&mut state, &view, answer(ask, Answer::Memory(PLENTY)));
            } else if let Some(change) = fx.changes.pop() {
                let msg = read(change, |id| {
                    if id == key_id() && key_there {
                        Ok(Vec::new())
                    } else if id == vault_id() && vault_there {
                        Ok(file.clone())
                    } else {
                        gone()
                    }
                });
                fx = send(&mut state, &view, msg);
            } else {
                break;
            }
        }
        assert!(fx.jobs.is_empty() && !state.busy());
        assert!(state.problem.as_ref().is_some_and(why));
        assert!(!holds_a_try(&state));
        assert!(state.picked().is_some() && state.pass.secret().as_str() == "abc");
    }
}

/// Invariant: a key file for Unlock is a file of Files that is not a vault: an Outbox file, a vault of Files or a handle the session does not hold is refused and nothing is chosen or remembered.
/// Regression: the key file press took an Outbox file once the chooser chained the Outbox before Files.
/// Owner: app
#[test]
fn a_key_file_is_chosen_from_files_only() {
    let view = ready_view();
    let mut state = picked(&view, "");
    // Handle 0 is the Outbox's file, 9 none.
    for (id, name) in [
        (FileId::minted(0), "out.key"),
        (vault_id(), "a.vault"),
        (FileId::minted(9), "gone.key"),
    ] {
        drop(send(&mut state, &view, Press::KeyPick(id, Text::of(name))));
        assert!(state.key_file.is_none() && state.key_files_used().is_empty());
    }
    drop(send(
        &mut state,
        &view,
        Press::KeyPick(key_id(), Text::of("k.key")),
    ));
    assert!(state.key_file.is_some());
}

/// Invariant: a lock wipes the passphrase typed, its copy for the job, what the press read and the key file's key of a vault just made.
/// Regression: a secret of an unlock outlived a lock.
/// Owner: app
#[test]
fn a_lock_wipes_what_unlock_holds() {
    let (view, file) = (ready_view(), vault_file(false));
    let mut state = State::new();
    drop(send(
        &mut state,
        &view,
        open(vault_id(), true, Some([8; 32])),
    ));
    type_in(&mut state, &view, "abc");
    drop(send(
        &mut state,
        &view,
        Press::KeyPick(key_id(), Text::of("k.key")),
    ));
    // Up to the second reading of the free memory, with the vault and the key file read.
    let mut fx = send(&mut state, &view, Press::Unlock);
    for _ in 0..3 {
        fx = next(&mut state, &view, fx, &file, PLENTY);
    }
    assert!(AtLock::holds(&state.pass).typed && state.pending.phrase.is_some());
    assert!(state.held.vault.is_some() && state.held.parts.is_some() && state.holds_made_parts());
    state.at_lock();
    assert!(!state.holds_a_secret());
}

/// Invariant: a file chosen as the key file is remembered by name, once, past choosing another and leaving the page, so that deleting it from a stick takes a hold.
/// Regression: a key file chosen for Unlock was deleted from a stick by a tap, as a plain file is.
/// Owner: app
#[test]
fn a_chosen_key_file_is_remembered_by_name_past_the_page() {
    let view = ready_view();
    let mut state = picked(&view, "");
    // The second press on other.bin takes it away again.
    for (n, name) in [
        (101, "k.bin"),
        (102, "other.bin"),
        (102, "other.bin"),
        (102, "other.bin"),
    ] {
        drop(send(
            &mut state,
            &view,
            Press::KeyPick(FileId::minted(n), Text::of(name)),
        ));
    }
    drop(send(&mut state, &view, Press::Back));
    let used: Vec<&str> = state.key_files_used().iter().map(Text::as_str).collect();
    assert_eq!(used, ["k.bin", "other.bin"]);
}

/// Invariant: leaving the page ends a try and drops its copy of the passphrase, keeps the passphrase typed and the pick for the page shown again, and an answer that comes after it, a file's or the job's, opens nothing.
/// Regression: a vault opened after the person left Unlock, or the passphrase typed was gone when they came back.
/// Owner: app
#[test]
fn a_page_left_keeps_the_passphrase_and_a_late_answer_opens_nothing() {
    let (view, file) = (ready_view(), vault_file(false));
    for at_the_job in [false, true] {
        let mut state = picked(&view, "abc");
        let mut fx = send(&mut state, &view, Press::Unlock);
        fx = next(&mut state, &view, fx, &file, PLENTY);
        let late = if at_the_job {
            work(to_job(&mut state, &view, fx, &file)).1
        } else {
            read(fx.changes.remove(0), |_| Ok(file.clone()))
        };
        drop(told(&mut state, &view, &Notice::Left));
        assert!(!holds_a_try(&state), "the try's copy is dropped");
        assert_eq!(state.pass.secret().as_str(), "abc", "the field is kept");
        assert!(state.picked().is_some());
        let fx = send(&mut state, &view, late);
        assert!(fx.outs.is_empty() && fx.asks.is_empty() && fx.jobs.is_empty());
        assert!(!state.busy() && !holds_a_try(&state));
    }
}

/// Invariant: a wrong passphrase says so, with whether a key file was tried, and keeps the page for another try; the right one hands up the vault of the file picked, with that file's digest and the key file to remove, and once the vault area keeps it nothing of the try is held.
/// Regression: a failed open ended the page, an open that worked was not handed up, or the key file stayed chosen for the next vault.
/// Owner: app
#[test]
fn an_open_is_handed_up_and_a_wrong_passphrase_is_said() {
    let (view, file) = (ready_view(), vault_file(true));
    let mut state = picked(&view, "abc");
    let job = job_of(&mut state, &view, &file);
    assert!(finish(&mut state, &view, job).outs.is_empty());
    assert!(matches!(
        state.problem,
        Some(Problem::Wrong { key_file: false })
    ));
    // The key file chosen, and a letter too many.
    drop(send(
        &mut state,
        &view,
        Press::KeyPick(key_id(), Text::of("k.key")),
    ));
    type_in(&mut state, &view, "d");
    let job = job_of(&mut state, &view, &file);
    assert!(finish(&mut state, &view, job).outs.is_empty());
    assert!(matches!(
        state.problem,
        Some(Problem::Wrong { key_file: true })
    ));
    drop(send(&mut state, &view, Msg::Key(Key::Backspace)));
    let job = job_of(&mut state, &view, &file);
    let fx = finish(&mut state, &view, job);
    let opened = handed_up(&fx).expect("the vault is handed up");
    assert_eq!((opened.file, opened.key_file), (vault_id(), Some(key_id())));
    assert_eq!(
        opened.sha,
        Some(faraday_crypto::sha256_whole(test_compute(), &file))
    );
    assert!(state.problem.is_none() && !state.busy());
    drop(send(&mut state, &view, Msg::Kept));
    assert!(!state.holds_a_secret() && state.picked().is_none() && state.key_file.is_none());
}

/// Invariant: a stick put in while the job ran refuses the answer, whether the passphrase was right or wrong, and the vault just made keeps its key file's key, so it opens with the passphrase alone once the stick is out.
/// Regression: the key file of a made vault was used up by an unlock a stick refused (main 8e3297902, ce9db710e).
/// Owner: app
#[test]
fn a_stick_put_in_meanwhile_refuses_the_answer_and_keeps_the_made_key() {
    let (view, stick, file) = (ready_view(), stick_view(), vault_file(true));
    for right in [false, true] {
        let mut state = State::new();
        drop(send(
            &mut state,
            &view,
            open(vault_id(), true, Some(KEY_BYTES)),
        ));
        type_in(&mut state, &view, if right { "abc" } else { "abd" });
        let job = job_of(&mut state, &view, &file);
        assert!(!state.holds_made_parts(), "the job took the key");
        let fx = finish(&mut state, &stick, job);
        assert!(fx.outs.is_empty());
        assert!(matches!(state.problem, Some(Problem::RemoveFirst)));
        assert!(state.holds_made_parts());
        if right {
            let job = job_of(&mut state, &view, &file);
            assert!(handed_up(&finish(&mut state, &view, job)).is_some());
        }
    }
}

/// Invariant: a wrong passphrase gives the made vault's key file's key back for another try, and a try that did not use that key never gives the person's chosen key file back as the made one.
/// Regression: a made vault tried with a key file the person chose kept that key file as its own and used it again after the choice was cleared.
/// Owner: app
#[test]
fn a_chosen_key_file_is_not_kept_as_the_made_one() {
    let (view, file) = (ready_view(), vault_file(true));
    for made in [None, Some(KEY_BYTES)] {
        let mut state = State::new();
        drop(send(&mut state, &view, open(vault_id(), true, made)));
        type_in(&mut state, &view, "abd");
        drop(send(
            &mut state,
            &view,
            Press::KeyPick(key_id(), Text::of("k.key")),
        ));
        let job = job_of(&mut state, &view, &file);
        assert!(finish(&mut state, &view, job).outs.is_empty());
        assert!(matches!(
            state.problem,
            Some(Problem::Wrong { key_file: true })
        ));
        assert_eq!(state.holds_made_parts(), made.is_some());
    }
}

/// Invariant: a stick arriving empties the passphrase typed and ends a try still reading, whose late answer starts nothing.
/// Regression: a passphrase typed before a stick was attached was still there to be used once the stick was out (KEYS.md §2, "Transient input").
/// Owner: app
#[test]
fn a_stick_arriving_empties_the_passphrase() {
    let (view, stick, file) = (ready_view(), stick_view(), vault_file(false));
    let mut state = picked(&view, "abc");
    let fx = send(&mut state, &view, Press::Unlock);
    let mut fx = next(&mut state, &view, fx, &file, PLENTY);
    assert!(holds_a_try(&state));
    AtLock::stick_arrived(&mut state);
    drop(told(
        &mut state,
        &stick,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
    ));
    assert!(!state.holds_a_secret());
    assert!(matches!(state.problem, Some(Problem::RemoveFirst)));
    let late = read(fx.changes.remove(0), |_| Ok(file.clone()));
    let fx = send(&mut state, &view, late);
    assert!(fx.asks.is_empty() && !state.busy() && !state.holds_a_secret());
}

/// Invariant: a vault just made is unlocked once even while another try runs: its Open ends that try, the made key is held for the page, and the old answer is dropped, never taken as the made vault's; a vault opened from the list does not end a try.
/// Regression: a made vault's Open was dropped without a word while Unlock was busy, and its key with it (F301) (main 66f190cd4, b849764be).
/// Owner: app
#[test]
fn a_made_vault_is_picked_while_busy() {
    let (view, file) = (ready_view(), vault_file(false));
    let mut state = picked(&view, "abc");
    let old = job_of(&mut state, &view, &file);
    drop(send(&mut state, &view, open(other_id(), false, None)));
    assert!(state.picked().is_some_and(|p| p.file == vault_id()));
    drop(send(
        &mut state,
        &view,
        open(other_id(), true, Some(KEY_BYTES)),
    ));
    assert!(state.picked().is_some_and(|p| p.file == other_id()));
    assert!(state.holds_made_parts());
    // The first try's answer is owed: nothing starts until it has come.
    assert!(send(&mut state, &view, Press::Unlock).asks.is_empty());
    let fx = finish(&mut state, &view, old);
    assert!(fx.outs.is_empty() && fx.jobs.is_empty());
    assert!(state.holds_made_parts() && !state.busy());
    assert!(state.picked().is_some_and(|p| p.file == other_id()));
}

/// Invariant: after Back during a job the page is free at once: the list's Open picks a vault and its press starts, and the abandoned job's answer is dropped, never taken for the new pick's job, even for the same vault.
/// Regression: after Back the page stayed busy, every press saying the vault unlocks, until the abandoned job ended.
/// Owner: app
#[test]
fn an_open_after_back_during_a_job_is_taken_and_the_old_answer_is_dropped() {
    let (view, file) = (ready_view(), vault_file(false));
    let mut state = picked(&view, "abc");
    let old = job_of(&mut state, &view, &file);
    drop(send(&mut state, &view, Press::Back));
    assert!(!state.busy());
    drop(send(&mut state, &view, open(vault_id(), false, None)));
    type_in(&mut state, &view, "abc");
    let new = job_of(&mut state, &view, &file);
    assert!(finish(&mut state, &view, old).outs.is_empty());
    assert!(state.busy(), "the new job is still waited for");
    assert!(handed_up(&finish(&mut state, &view, new)).is_some());
    assert!(!state.busy());
}

/// Invariant: the open is held to the memory free once the vault is read, not at the press: too little then stops it for memory, and a computer that gives no figure leaves the file's own length to decide.
/// Regression: the job's memory limits used the figure read before the vault was copied, so they were looser than the memory really left, or a document that needed more than the memory free was parsed (F206 point 4).
/// Owner: app
#[test]
fn free_memory_is_read_again_with_the_vault_held() {
    let (view, file) = (ready_view(), vault_file(false));
    for (left, opens) in [(Some(50), false), (None, true)] {
        let mut state = picked(&view, "abc");
        let fx = send(&mut state, &view, Press::Unlock);
        let fx = next(&mut state, &view, fx, &file, PLENTY);
        let fx = next(&mut state, &view, fx, &file, PLENTY);
        let mut fx = next(&mut state, &view, fx, &file, left);
        let job = fx.jobs.pop().expect("the job starts on the second reading");
        let fx = finish(&mut state, &view, job);
        assert_eq!(handed_up(&fx).is_some(), opens);
        assert_eq!(
            matches!(
                state.problem,
                Some(Problem::Stopped(
                    faraday_vault::file::Error::Memory(_),
                    Some(50)
                ))
            ),
            !opens
        );
    }
}

/// Invariant: a press while a try is under way is refused with one note and changes nothing; Back is taken, and a key typed says nothing.
/// Regression: a press on a key file or on Unlock while the vault unlocked was dropped without a word.
/// Owner: app
#[test]
fn a_press_while_the_vault_unlocks_gives_one_note() {
    let view = ready_view();
    let mut state = picked(&view, "abc");
    drop(send(&mut state, &view, Press::Unlock));
    let fx = send(
        &mut state,
        &view,
        Press::KeyPick(key_id(), Text::of("k.key")),
    );
    assert_eq!(fx.refused.len(), 1);
    assert!(state.key_file.is_none());
    let typed = Press::PassKey(Typed {
        key: Key::Char('x'),
        by: KeyBy::Hardware,
    });
    assert!(send(&mut state, &view, typed).refused.is_empty());
    let fx = send(&mut state, &view, Press::Back);
    assert!(fx.refused.is_empty() && matches!(fx.outs.as_slice(), [Out::Left]));
}

/// Invariant: a lock that stops ends a try wherever it stood, so an answer given back after the stop, a file's or the job's, opens nothing, and Unlock can be pressed again.
/// Regression: an Unlock still asking for the vault's bytes when Lock was pressed went on after a stop and opened its vault on a device left alone.
/// Owner: app
#[test]
fn a_lock_that_stops_ends_a_try() {
    let (view, file) = (ready_view(), vault_file(false));
    for at_the_job in [false, true] {
        let mut state = picked(&view, "abc");
        let fx = send(&mut state, &view, Press::Unlock);
        let mut fx = next(&mut state, &view, fx, &file, PLENTY);
        let late = if at_the_job {
            work(to_job(&mut state, &view, fx, &file)).1
        } else {
            read(fx.changes.remove(0), |_| Ok(file.clone()))
        };
        drop(told(&mut state, &view, &Notice::LockStopped));
        assert!(!holds_a_try(&state));
        let fx = send(&mut state, &view, late);
        assert!(fx.outs.is_empty() && fx.asks.is_empty());
        assert_eq!(send(&mut state, &view, Press::Unlock).asks.len(), 1);
    }
}

/// Invariant: a lock that stops while the job of an earlier pick runs under a vault just made ends the wait for it, so Unlock can be pressed.
/// Regression: the stop ended only a press under way; the stopped job's answer never came, and Unlock stayed busy until the page was left.
/// Owner: app
#[test]
fn a_lock_that_stops_with_a_job_and_no_press_ends_the_wait() {
    let (view, file) = (ready_view(), vault_file(false));
    let mut state = picked(&view, "abc");
    drop(job_of(&mut state, &view, &file));
    drop(send(&mut state, &view, open(other_id(), true, None)));
    assert!(state.busy());
    drop(told(&mut state, &view, &Notice::LockStopped));
    assert_eq!(send(&mut state, &view, Press::Unlock).asks.len(), 1);
}

/// Invariant: a vault the boot import brought is unlocked with the passphrase typed on the import's page, and the import is told only of a try that did not open: a wrong passphrase, or an empty one.
/// Regression: the import's Unlock refused a passphrase it had been given, or a wrong one left the import waiting with no word, or an opened vault was reported as not opened.
/// Owner: app
#[test]
fn a_vault_the_import_brought_opens_with_its_passphrase_or_the_import_is_told_why() {
    let (view, file) = (ready_view(), vault_file(false));
    let mut state = State::new();
    let fx = send(&mut state, &view, brought_in("abd"));
    let job = to_job(&mut state, &view, fx, &file);
    let fx = finish(&mut state, &view, job);
    assert!(handed_up(&fx).is_none());
    assert!(matches!(told_import(&fx), Some(UnlockAnswer::Wrong)));
    let mut state = State::new();
    let fx = send(&mut state, &view, brought_in(""));
    let fx = next(&mut state, &view, fx, &file, PLENTY);
    assert!(matches!(
        told_import(&fx),
        Some(UnlockAnswer::Refused(UnlockWhy::TypeThePassphrase))
    ));
    let mut state = State::new();
    let fx = send(&mut state, &view, brought_in("abc"));
    let job = to_job(&mut state, &view, fx, &file);
    let fx = finish(&mut state, &view, job);
    assert!(handed_up(&fx).is_some_and(|o| o.file == vault_id()));
    assert!(told_import(&fx).is_none());
}

/// Invariant: a vault the boot import brought while another unlock is under way starts nothing and the import is told; the unlock under way goes on with its own passphrase.
/// Regression: the import's Unlock replaced the field of the unlock under way, or kept the passphrase it was refused with.
/// Owner: app
#[test]
fn an_import_unlock_during_another_unlock_is_refused() {
    let (view, file) = (ready_view(), vault_file(false));
    let mut state = picked(&view, "abc");
    let mine = send(&mut state, &view, Press::Unlock);
    let fx = send(&mut state, &view, brought_in("theirs"));
    assert!(fx.asks.is_empty() && fx.changes.is_empty());
    assert!(matches!(told_import(&fx), Some(UnlockAnswer::Ended)));
    let job = to_job(&mut state, &view, mine, &file);
    let fx = finish(&mut state, &view, job);
    assert!(handed_up(&fx).is_some() && told_import(&fx).is_none());
}

/// Invariant: however the import's unlock ends before its answer (a stick arriving, the page left, Back, a lock that stops, a vault just made picked over it), the import is told once, with the stick named where it is the reason.
/// Regression: the try ended with no answer and the import stayed on "Unlocking" until Cancel, which also dropped the vault from its offer.
/// Owner: app
#[test]
fn every_way_the_imports_unlock_ends_tells_the_import() {
    let (view, stick) = (ready_view(), stick_view());
    let sticks = Notice::Facts(faraday_kernel::FactsChanged::Sticks);
    for way in ["stick", "left", "back", "lock", "made"] {
        let mut state = State::new();
        drop(send(&mut state, &view, brought_in("abc")));
        let fx = match way {
            "stick" => told(&mut state, &stick, &sticks),
            "left" => told(&mut state, &view, &Notice::Left),
            "back" => send(&mut state, &view, Press::Back),
            "lock" => told(&mut state, &view, &Notice::LockStopped),
            _ => send(&mut state, &view, open(other_id(), true, None)),
        };
        let answers = fx.outs.iter().filter(|o| matches!(o, Out::NotOpened(..)));
        assert_eq!(answers.count(), 1, "{way}");
        assert!(
            match told_import(&fx) {
                Some(UnlockAnswer::Refused(UnlockWhy::RemoveFirst)) => way == "stick",
                Some(UnlockAnswer::Ended) => way != "stick",
                _ => false,
            },
            "{way}"
        );
    }
}

/// Unlock at **Open this copy?**, the passphrase still in its field as the vault area asks.
fn at_the_question(view: &TestView) -> State {
    let mut state = picked(view, "abc");
    let older = Older {
        mine: 1,
        seen: 2,
        from: None,
    };
    drop(send(&mut state, view, Msg::Older(older)));
    assert!(!state.holds_a_secret(), "nothing of the try is kept");
    state
}

/// Invariant: an older copy opens only at Open: Keep locked, Escape, Back and leaving the page each close it, answered once, and no other key or press answers the question.
/// Regression: Enter opened the older copy, or the page left with the question up kept the copy's key in memory with nobody asked.
/// Owner: app
#[test]
fn an_older_copy_opens_only_when_open_is_pressed() {
    let view = ready_view();
    for way in ["keep", "escape", "back", "left"] {
        let mut state = at_the_question(&view);
        for msg in [Msg::Key(Key::Enter), Press::Unlock.into()] {
            let fx = send(&mut state, &view, msg);
            assert!(fx.outs.is_empty() && fx.asks.is_empty());
        }
        let mut outs = Vec::new();
        for _ in 0..2 {
            let fx = match way {
                "keep" => send(&mut state, &view, Press::OlderKeep),
                "escape" => send(&mut state, &view, Msg::Key(Key::Escape)),
                "back" => send(&mut state, &view, Press::Back),
                _ => told(&mut state, &view, &Notice::Left),
            };
            outs.extend(fx.outs);
        }
        let mut answers = outs.iter().filter_map(|o| match o {
            Out::Older(open) => Some(*open),
            _ => None,
        });
        assert_eq!(
            (answers.next(), answers.next()),
            (Some(false), None),
            "{way}"
        );
        assert!(state.picked().is_none(), "{way}");
    }
    let mut state = at_the_question(&view);
    let first = send(&mut state, &view, Press::OlderOpen);
    assert!(matches!(first.outs.as_slice(), [Out::Older(true)]));
    assert!(
        send(&mut state, &view, Press::OlderOpen).outs.is_empty(),
        "answered once"
    );
}
