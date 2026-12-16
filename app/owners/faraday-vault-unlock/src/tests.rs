//! Unlock: what refuses it and in which order, that the passphrase checked is the passphrase
//! used, what a lock or a page left wipes, and what a stale answer does.

use std::sync::OnceLock;

use faraday_app_test::{TestView, seen, test_compute};
use faraday_crypto::Zeroizing;
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Feature, FileId, Notice, route};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::SEAL_RANDOM_LEN;
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Cost;

use crate::need::{LIGHT_MIB, refusal};
use crate::problem::Problem;
use crate::state::Stage;
use crate::{Msg, Open, Press, State, VaultUnlock};

/// A Light vault, made once for the tests that open one.
fn vault_file() -> &'static Vec<u8> {
    static FILE: OnceLock<Vec<u8>> = OnceLock::new();
    FILE.get_or_init(|| {
        StretchJob::make(
            [7; 16],
            Text::of("t"),
            Cost {
                memory_kib: LIGHT_MIB * 1024,
                passes: 3,
                lanes: faraday_vault::file::LANES,
            },
            SecretText::of("abc"),
            Zeroizing::new([9; SEAL_RANDOM_LEN]),
            None,
        )
        .run(test_compute())
        .into_made()
        .unwrap_or_default()
    })
}

fn ready_view() -> TestView {
    TestView::device()
        .with_selftest_passed()
        .with_outbox_named("out.key")
        .with_inbox_file("k.key", FileKind::Other)
        .with_inbox_file("k.bin", FileKind::Other)
        .with_inbox_file("other.bin", FileKind::Other)
        .with_inbox_file("a.vault", FileKind::Vault)
}

fn typed(state: &mut State, text: &str, view: &TestView) {
    let cx = view.ctx();
    let _ = pass::update(&mut state.pass, pass::Msg::Fill(SecretText::of(text)), &cx);
}

fn picked(made: bool) -> State {
    let mut state = State::new();
    let view = ready_view();
    let cx = view.ctx();
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Open(Open {
            file: FileId::minted(1),
            name: Text::of("a.kdbx"),
            made,
            parts: None,
            waits: false,
        }),
        &cx,
    ));
    state
}

/// Presses Unlock and answers the memory ask: the refusals' first half.
fn press(
    state: &mut State,
    view: &TestView,
    free: Option<u32>,
) -> faraday_app_test::Seen<Msg, crate::Out> {
    let cx = view.ctx();
    let fx = seen(VaultUnlock::update(state, Msg::Press(Press::Unlock), &cx));
    assert_eq!(fx.asks.len(), 1);
    seen(VaultUnlock::update(state, Msg::Checked(free), &cx))
}

/// Invariant: Unlock refuses in `main`'s order: a stick or a self-test not passed first, then an empty passphrase.
/// Regression: an empty passphrase was worded while a stick was in the way, or a try started before the self-test passed.
/// Owner: app
#[test]
fn unlock_refuses_in_main_s_order() {
    // The self-test has not passed, and the passphrase is empty too: the first refusal.
    let view = TestView::device();
    let mut state = picked(false);
    let fx = press(&mut state, &view, Some(4096));
    assert!(fx.changes.is_empty() && fx.jobs.is_empty());
    assert!(matches!(state.problem, Some(Problem::RemoveFirst)));
    assert!(!state.busy());
    // The self-test has passed: the empty passphrase is next.
    let view = ready_view();
    let fx = press(&mut state, &view, Some(4096));
    assert!(fx.changes.is_empty());
    assert!(matches!(state.problem, Some(Problem::TypeThePassphrase)));
    assert!(!state.holds_a_secret());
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

/// Invariant: the passphrase checked is the passphrase used: a key typed after the press changes neither the field nor the copy the job takes.
/// Regression: a passphrase typed between the checks and the job was the one opened with.
/// Owner: app
#[test]
fn the_passphrase_checked_is_the_passphrase_used() {
    let view = ready_view();
    let mut state = picked(false);
    typed(&mut state, "abc", &view);
    let cx = view.ctx();
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::Unlock),
        &cx,
    ));
    assert_eq!(fx.asks.len(), 1);
    assert!(state.busy());
    for key in [Key::Char('x'), Key::Backspace, Key::Backspace, Key::Enter] {
        let _ = seen(VaultUnlock::update(&mut state, Msg::Key(key), &cx));
    }
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::Pass(pass::Press::Eye)),
        &cx,
    ));
    // A second press while one is under way starts nothing.
    let again = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::Unlock),
        &cx,
    ));
    assert!(again.asks.is_empty() && again.changes.is_empty());
    // The answer: the copy is the field as it was at the press. (Asking Files for the vault is a
    // change served by the session owner: the step is tested up to it.)
    assert!(crate::update::begin(&mut state, Some(4096), &cx).is_some_and(|r| r.is_ok()));
    assert_eq!(state.pass.secret().as_str(), "abc");
    assert_eq!(
        state.pending.phrase.as_ref().map(SecretText::as_str),
        Some("abc")
    );
    assert_eq!(state.stage, Stage::Vault);
}

/// Invariant: an empty key file is refused naming it, after the passphrase and before the memory, and nothing the press read stays.
/// Regression: a key file refused left the passphrase's copy or the vault's bytes held, or the unlock ended with no word when the key file could not be read (main c5bcd5b03).
/// Owner: app
#[test]
fn a_refused_key_file_names_it_and_holds_nothing() {
    let view = ready_view();
    let mut state = picked(false);
    let cx = view.ctx();
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::KeyPick(FileId::minted(100), Text::of("k.key"))),
        &cx,
    ));
    // The press has read the vault and asked for the key file.
    state.stage = Stage::Key;
    state.owed = 1;
    state.pending.phrase = Some(SecretText::of("abc"));
    state.held.vault = Some(Zeroizing::new(vault_file().clone()));
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::KeyFile(Ok(Bytes::new(Vec::new()))),
        &cx,
    ));
    assert!(fx.jobs.is_empty());
    assert!(matches!(
        &state.problem,
        Some(Problem::KeyFile(faraday_vault::kdbx::keyfile::KeyFileError::Empty, name)) if name.as_str() == "k.key"
    ));
    assert!(state.pending.phrase.is_none() && state.held.vault.is_none());
    assert!(!state.busy());
}

/// Invariant: a key file for Unlock is a file of Files that is not a vault: an Outbox file, a vault of Files or a handle the session does not hold is refused and nothing is chosen or remembered.
/// Regression: the key file press took an Outbox file once the chooser chained the Outbox before Files.
/// Owner: app
#[test]
fn a_key_file_is_chosen_from_files_only() {
    let view = ready_view();
    let mut state = picked(false);
    let cx = view.ctx();
    // Handle 0 is the Outbox's file, 103 a vault of Files, 9 none.
    for (n, name) in [(0, "out.key"), (103, "a.vault"), (9, "gone.key")] {
        let _ = seen(route::<VaultUnlock>(
            &mut state,
            Msg::Press(Press::KeyPick(FileId::minted(n), Text::of(name))),
            &cx,
        ));
        assert!(state.key_file.is_none() && state.key_files_used().is_empty());
    }
    let _ = seen(route::<VaultUnlock>(
        &mut state,
        Msg::Press(Press::KeyPick(FileId::minted(100), Text::of("k.key"))),
        &cx,
    ));
    assert!(state.key_file.is_some());
}

/// Invariant: a lock wipes the passphrase typed, its copy for the job, what the press read and the key file's key of a vault just made.
/// Regression: a secret of an unlock outlived a lock.
/// Owner: app
#[test]
fn a_lock_wipes_what_unlock_holds() {
    let view = ready_view();
    let mut state = picked(true);
    typed(&mut state, "abc", &view);
    state.pending.phrase = Some(SecretText::of("abc"));
    state.held.vault = Some(Zeroizing::new(vec![1, 2, 3]));
    state.held.parts = faraday_keys::UnlockParts::read(Some(&[7; 32])).ok();
    state.made_parts.0 = faraday_keys::UnlockParts::read(Some(&[8; 32])).ok();
    assert!(state.holds_a_secret());
    assert!(state.holds_made_parts());
    state.at_lock();
    assert!(!state.holds_a_secret());
    assert!(!state.holds_made_parts());
}

/// Invariant: a file chosen as the key file is remembered by name until the next lock, past choosing another and leaving the page, so that deleting it from a stick takes a hold.
/// Regression: a key file chosen for Unlock was deleted from a stick by a tap, as a plain file is.
/// Owner: app
#[test]
fn a_chosen_key_file_is_remembered_by_name_until_the_next_lock() {
    let view = ready_view();
    let mut state = picked(false);
    let cx = view.ctx();
    assert!(state.key_files_used().is_empty());
    for (n, name) in [(101, "k.bin"), (102, "other.bin"), (102, "other.bin")] {
        let _ = seen(route::<VaultUnlock>(
            &mut state,
            Msg::Press(Press::KeyPick(FileId::minted(n), Text::of(name))),
            &cx,
        ));
    }
    let _ = seen(VaultUnlock::notice(&mut state, &Notice::Left, &cx));
    let used: Vec<&str> = state.key_files_used().iter().map(Text::as_str).collect();
    assert_eq!(used, ["k.bin", "other.bin"]);
}

/// Invariant: leaving the page ends a press under way and drops its copy of the passphrase, keeps the passphrase typed and the pick for the page shown again until a lock, and a job's answer after it is dropped, opening nothing.
/// Regression: a vault opened after the person left Unlock, or the passphrase typed was gone when they came back, or a lock kept it.
/// Owner: app
#[test]
fn a_page_left_keeps_the_passphrase_until_a_lock_and_a_stale_answer_is_dropped() {
    let view = ready_view();
    let mut state = picked(true);
    typed(&mut state, "abc", &view);
    let cx = view.ctx();
    state.pending.phrase = Some(SecretText::of("abc"));
    state.running = Some((1, FileId::minted(1)));
    state.stage = Stage::Job;
    let _ = seen(VaultUnlock::notice(&mut state, &Notice::Left, &cx));
    assert!(
        state.pending.phrase.is_none(),
        "the press's copy is dropped"
    );
    assert!(
        AtLock::holds(&state.pass).typed,
        "the passphrase typed is kept"
    );
    assert!(state.picked().is_some());
    let stretched =
        StretchJob::open(vault_file().clone(), SecretText::of("abc")).run(test_compute());
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Opened(1, Box::new(stretched)),
        &cx,
    ));
    assert!(fx.outs.is_empty());
    assert!(!state.busy());
    state.at_lock();
    assert!(!state.holds_a_secret());
}

/// Invariant: a wrong passphrase says so and keeps the page for another try; the right one goes up to the vault area with the key file to remove.
/// Regression: a failed open ended the page, or an open that worked was not handed up.
/// Owner: app
#[test]
fn an_open_is_handed_up_and_a_wrong_passphrase_is_said() {
    let view = ready_view();
    let cx = view.ctx();
    for (phrase, works) in [("abd", false), ("abc", true)] {
        let mut state = picked(false);
        state.stage = Stage::Job;
        state.running = Some((1, FileId::minted(1)));
        let stretched =
            StretchJob::open(vault_file().clone(), SecretText::of(phrase)).run(test_compute());
        let fx = seen(VaultUnlock::update(
            &mut state,
            Msg::Opened(1, Box::new(stretched)),
            &cx,
        ));
        assert_eq!(fx.outs.len(), usize::from(works));
        assert_eq!(
            matches!(state.problem, Some(Problem::Wrong { key_file: false })),
            !works
        );
        assert!(state.picked().is_some() && !state.busy());
    }
}

/// A stick, as the view lists one.
fn a_stick() -> faraday_port::storage::StickInfo {
    faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(Text::of("s")),
        label: Text::of("s"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }
}

/// A failed try of the Light vault with `key`'s key file, as a job answers it.
fn tried_with(key: u8) -> faraday_keys::job::Stretched {
    StretchJob::open(vault_file().clone(), SecretText::of("abd"))
        .keyed(faraday_keys::UnlockParts::read(Some(&[key; 32])).expect("a 32-byte key file"))
        .run(test_compute())
}

/// Invariant: a stick put in while the job ran refuses the answer, and the vault just made keeps its key file's key for another try.
/// Regression: the key file of a made vault was used up by an unlock a stick refused (main 8e3297902, ce9db710e).
/// Owner: app
#[test]
fn a_stick_put_in_meanwhile_refuses_the_answer() {
    let stick = TestView::device()
        .with_selftest_passed()
        .with_sticks(vec![a_stick()]);
    let cx = stick.ctx();
    let mut state = picked(true);
    state.stage = Stage::Job;
    state.used_made = true;
    state.running = Some((1, FileId::minted(1)));
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Opened(1, Box::new(tried_with(7))),
        &cx,
    ));
    assert!(fx.outs.is_empty());
    assert!(matches!(state.problem, Some(Problem::RemoveFirst)));
    assert!(state.holds_made_parts());
}

/// Invariant: a try that did not use the made vault's key file's key never gives a key file back as the made one, so the person's own choice is not overridden.
/// Regression: a made vault tried with a key file the person chose kept that key file as its own and used it again after the choice was cleared.
/// Owner: app
#[test]
fn a_chosen_key_file_is_not_kept_as_the_made_one() {
    let view = ready_view();
    let cx = view.ctx();
    let key = |n: u8| faraday_keys::UnlockParts::read(Some(&[n; 32])).ok();
    let mut state = picked(true);
    // The job starts through `room` with the made vault holding no key and a chosen key file read.
    let start = |state: &mut State, chosen: u8| {
        state.stage = Stage::Room;
        state.owed = 1;
        state.pending.phrase = Some(SecretText::of("abd"));
        state.held.vault = Some(Zeroizing::new(vault_file().clone()));
        state.held.parts = key(chosen);
        let fx = seen(VaultUnlock::update(state, Msg::Room(Some(4096)), &cx));
        assert_eq!(fx.jobs.len(), 1);
    };
    start(&mut state, 5);
    assert!(state.tried && !state.used_made);
    let t = state.ticket;
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Opened(t, Box::new(tried_with(5))),
        &cx,
    ));
    assert!(matches!(
        state.problem,
        Some(Problem::Wrong { key_file: true })
    ));
    assert!(!state.holds_made_parts());
    // The made key's own failed try gives it back for another.
    state.made_parts.0 = key(7);
    start(&mut state, 5);
    assert!(state.used_made);
    let t = state.ticket;
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Opened(t, Box::new(tried_with(7))),
        &cx,
    ));
    assert!(state.holds_made_parts());
}

/// Invariant: a stick arriving empties the passphrase typed and its copy.
/// Regression: a passphrase typed before a stick was attached was still there to be used once the stick was out (KEYS.md §2, "Transient input").
/// Owner: app
#[test]
fn a_stick_arriving_empties_the_passphrase() {
    let view = ready_view();
    let mut state = picked(false);
    typed(&mut state, "abc", &view);
    state.pending.phrase = Some(SecretText::of("abc"));
    state.stage = Stage::Vault;
    state.owed = 1;
    assert!(state.holds_a_secret());
    let stick = TestView::device()
        .with_selftest_passed()
        .with_sticks(vec![a_stick()]);
    faraday_kernel::AtLock::stick_arrived(&mut state);
    let _ = seen(VaultUnlock::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &stick.ctx(),
    ));
    assert!(!state.holds_a_secret());
    assert!(matches!(state.problem, Some(Problem::RemoveFirst)));
}

/// Invariant: a vault just made is unlocked once even while another try runs: its Open ends that try, the made key is held for the page, and the old answer is dropped, never taken as the made vault's.
/// Regression: a made vault's Open was dropped without a word while Unlock was busy, and its key with it (F301) (main 66f190cd4, b849764be).
/// Owner: app
#[test]
fn a_made_vault_is_picked_while_busy() {
    let view = ready_view();
    let cx = view.ctx();
    let mut state = picked(false);
    state.stage = Stage::Job;
    state.running = Some((1, FileId::minted(1)));
    let open = |made, id| Open {
        file: FileId::minted(id),
        name: Text::of("b.kdbx"),
        made,
        parts: faraday_keys::UnlockParts::read(Some(&[7; 32])).ok(),
        waits: false,
    };
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Open(open(false, 2)),
        &cx,
    ));
    assert!(state.picked().is_some_and(|p| p.file == FileId::minted(1)));
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Open(open(true, 2)),
        &cx,
    ));
    assert!(
        state
            .picked()
            .is_some_and(|p| p.made && p.file == FileId::minted(2))
    );
    assert!(state.holds_made_parts());
    // The first try's answer is owed: nothing starts meanwhile, and the answer is dropped as
    // stale without being taken as the made vault's.
    assert!(state.busy());
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::Unlock),
        &cx,
    ));
    assert!(fx.asks.is_empty());
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Opened(
            1,
            Box::new(
                StretchJob::open(vault_file().clone(), SecretText::of("abc")).run(test_compute()),
            ),
        ),
        &cx,
    ));
    assert!(fx.outs.is_empty() && fx.jobs.is_empty());
    assert!(state.holds_made_parts() && !state.busy());
    assert!(state.picked().is_some_and(|p| p.made));
}

/// Invariant: after Back during a job the page is free at once: the list's Open picks the vault and its press starts, and the abandoned job's answer is dropped by its ticket, never taken for the new pick's job, even for the same vault.
/// Regression: after Back the page stayed busy, every press saying the vault unlocks, until the abandoned job ended.
/// Owner: app
#[test]
fn an_open_after_back_during_a_job_is_taken_and_the_old_answer_is_dropped() {
    let view = ready_view();
    let cx = view.ctx();
    let mut state = picked(false);
    state.stage = Stage::Job;
    state.running = Some((1, FileId::minted(1)));
    state.ticket = 1;
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::Back),
        &cx,
    ));
    assert!(!state.busy());
    let open = |id| Open {
        file: FileId::minted(id),
        name: Text::of("a.kdbx"),
        made: false,
        parts: None,
        waits: false,
    };
    let _ = seen(VaultUnlock::update(&mut state, Msg::Open(open(2)), &cx));
    assert!(state.picked().is_some_and(|p| p.file == FileId::minted(2)));
    assert!(!state.busy());
    // The same vault again, and its own job running under the next ticket.
    let _ = seen(VaultUnlock::update(&mut state, Msg::Open(open(1)), &cx));
    state.stage = Stage::Job;
    state.ticket = 2;
    state.running = Some((2, FileId::minted(1)));
    let opened = || {
        Box::new(StretchJob::open(vault_file().clone(), SecretText::of("abc")).run(test_compute()))
    };
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Opened(1, opened()),
        &cx,
    ));
    assert!(fx.outs.is_empty());
    assert!(state.busy() && state.stage == Stage::Job);
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Opened(2, opened()),
        &cx,
    ));
    assert_eq!(fx.outs.len(), 1);
    assert!(!state.busy());
}

/// Invariant: what this computer has free is read again once the vault is held, and the job starts only on that answer.
/// Regression: the job's memory limits used the figure read before the vault was copied, so they were looser than the memory really left.
/// Owner: app
#[test]
fn free_memory_is_read_again_with_the_vault_held() {
    let view = ready_view();
    let cx = view.ctx();
    let mut state = picked(false);
    typed(&mut state, "abc", &view);
    let first = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::Unlock),
        &cx,
    ));
    assert_eq!(first.asks.len(), 1);
    assert!(crate::update::begin(&mut state, Some(4096), &cx).is_some_and(|r| r.is_ok()));
    state.owed += 1;
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Vault(Ok(Bytes::new(vault_file().clone()))),
        &cx,
    ));
    assert_eq!(fx.asks.len(), 1);
    assert!(fx.jobs.is_empty());
    assert_eq!(state.stage, Stage::Room);
    // The press read 4096; the second reading says 50, and the job's limits are from that one.
    let fx = seen(VaultUnlock::update(&mut state, Msg::Room(Some(50)), &cx));
    assert!(fx.jobs.len() == 1 && fx.asks.is_empty());
    assert_eq!(state.free_mib, Some(50));
    assert_eq!(state.stage, Stage::Job);
    assert!(state.held.vault.is_none() && state.pending.phrase.is_none());
}

/// Invariant: the open's memory limits come from the free memory it is given: too little is a memory refusal, enough opens the vault, and none given leaves the file's own length to decide.
/// Regression: a document that needed more than the memory free was parsed, or a vault that fits was refused (F206 point 4).
/// Owner: app
#[test]
fn the_open_s_limits_follow_the_free_memory() {
    let view = ready_view();
    let mode = &view.ctx().view.mode;
    let run = |free| {
        crate::update::open_job(
            Zeroizing::new(vault_file().clone()),
            SecretText::of("abc"),
            free,
            mode,
        )
        .run(test_compute())
    };
    assert!(matches!(
        run(Some(50)).error(),
        Some(faraday_vault::file::Error::Memory(_))
    ));
    assert!(run(Some(4096)).error().is_none());
    assert!(run(None).error().is_none());
}

/// Invariant: while a press is under way or a job's answer is owed, only Back is taken; any other press, the eye included, is refused with one note, "Unlocking the vault", and changes nothing.
/// Regression: a press on a key file or on Unlock while the vault unlocked was dropped without a word.
/// Owner: app
#[test]
fn a_press_while_the_vault_unlocks_gives_one_note() {
    use crate::Refusal;
    use faraday_kernel::{Line, Worded};
    let view = ready_view();
    let mut state = picked(false);
    let cx = view.ctx();
    let key = Msg::Press(Press::KeyPick(FileId::minted(100), Text::of("k.key")));
    assert!(VaultUnlock::refuses(&state, &key, &cx.view).is_none());
    state.stage = Stage::Job;
    state.running = Some((1, FileId::minted(1)));
    for press in [
        Press::KeyPick(FileId::minted(100), Text::of("k.key")),
        Press::Unlock,
        Press::Pass(pass::Press::Box(pass::Which::First)),
        Press::Pass(pass::Press::Eye),
    ] {
        let refused = VaultUnlock::refuses(&state, &Msg::Press(press), &cx.view);
        let Some(refusal @ Refusal::Busy) = refused else {
            panic!("a press while the vault unlocks is not refused");
        };
        let said = view.showing(|_, show| refusal.words(show));
        assert!(matches!(said, Line::Filled(t) if t.as_str() == "Unlocking the vault"));
    }
    assert!(VaultUnlock::refuses(&state, &Msg::Press(Press::Back), &cx.view).is_none());
}

/// Invariant: a lock that stops ends an Unlock press at whatever step it was at, so the answers given back after the stop find no press and no vault is opened.
/// Regression: an Unlock still asking for the vault's bytes when Lock was pressed went on after a stop and opened its vault on a device left alone.
/// Owner: app
#[test]
fn a_lock_that_stops_ends_an_unlock_press_at_any_step() {
    for stage in [
        Stage::Free,
        Stage::Vault,
        Stage::Key,
        Stage::Room,
        Stage::Job,
    ] {
        let view = ready_view();
        let mut state = picked(false);
        state.pending.phrase = Some(SecretText::of("abc"));
        state.running = Some((1, FileId::minted(1)));
        state.stage = stage;
        let _ = seen(VaultUnlock::notice(
            &mut state,
            &Notice::LockStopped,
            &view.ctx(),
        ));
        assert!(!state.busy() && state.running.is_none(), "{stage:?}");
        assert!(state.pending.phrase.is_none());
    }
}

/// A vault the boot import brought, with the passphrase `text` typed on its page, as Files hands
/// it over.
fn brought_in(text: &str, view: &TestView) -> Msg {
    let _ = view;
    Msg::Import(Box::new(crate::Import {
        open: Open {
            file: FileId::minted(1),
            name: Text::of("a-2.kdbx"),
            made: false,
            parts: None,
            waits: false,
        },
        passphrase: SecretText::of(text),
    }))
}

/// Invariant: a vault the boot import brought is unlocked with the passphrase typed on the import's page, moved in whole: Unlock starts for that file, with that passphrase, and asks for nothing the person must type again.
/// Regression: the import's Unlock was dropped, or its passphrase was not moved into Unlock's field, so the vault stayed locked or Unlock refused an empty passphrase.
/// Owner: app
#[test]
fn a_vault_the_import_brought_unlocks_with_the_passphrase_it_took() {
    let view = ready_view();
    let cx = view.ctx();
    let mut state = State::new();
    let fx = seen(VaultUnlock::update(
        &mut state,
        brought_in("abc", &view),
        &cx,
    ));
    assert_eq!(
        fx.asks.len(),
        1,
        "the press started: the free memory is asked"
    );
    assert_eq!(state.picked().map(|p| p.file), Some(FileId::minted(1)));
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Checked(Some(4096)),
        &cx,
    ));
    assert!(state.problem.is_none(), "the passphrase was not empty");
    assert_eq!(fx.changes.len(), 1, "the vault's file is asked of Files");
    assert_eq!(
        state.pending.phrase.as_ref().map(SecretText::as_str),
        Some("abc")
    );
}

/// Invariant: a vault the boot import brought that opens is handed up and the import is not told it failed; one the passphrase does not open stays locked, says the passphrase is wrong, and tells the import.
/// Regression: a wrong passphrase of the import's Unlock left the import waiting with no word, or an opened vault was reported as not opened.
/// Owner: app
#[test]
fn a_wrong_passphrase_of_the_import_leaves_the_vault_locked_and_tells_the_import() {
    let view = ready_view();
    let cx = view.ctx();
    for (phrase, works) in [("abd", false), ("abc", true)] {
        let mut state = State::new();
        let _ = seen(VaultUnlock::update(
            &mut state,
            brought_in(phrase, &view),
            &cx,
        ));
        state.stage = Stage::Job;
        state.running = Some((1, FileId::minted(1)));
        let stretched =
            StretchJob::open(vault_file().clone(), SecretText::of(phrase)).run(test_compute());
        let fx = seen(VaultUnlock::update(
            &mut state,
            Msg::Opened(1, Box::new(stretched)),
            &cx,
        ));
        let failed = fx.outs.iter().any(|o| {
            matches!(o, crate::Out::NotOpened(f, faraday_kernel::feature::UnlockAnswer::Wrong) if *f == FileId::minted(1))
        });
        let opened = fx.outs.iter().any(|o| matches!(o, crate::Out::Opened(_)));
        assert_eq!(opened, works);
        assert_eq!(failed, !works);
        assert_eq!(
            matches!(state.problem, Some(Problem::Wrong { key_file: false })),
            !works
        );
    }
}

/// Invariant: a vault the boot import brought while another unlock is under way starts nothing, and its passphrase is wiped, not kept.
/// Regression: the import's Unlock replaced the field of the unlock under way, or kept the passphrase it was refused with.
/// Owner: app
#[test]
fn an_import_unlock_during_another_unlock_is_refused_and_wipes_its_passphrase() {
    let view = ready_view();
    let cx = view.ctx();
    let mut state = picked(false);
    typed(&mut state, "mine", &view);
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::Unlock),
        &cx,
    ));
    assert!(state.busy());
    let fx = seen(VaultUnlock::update(
        &mut state,
        brought_in("theirs", &view),
        &cx,
    ));
    assert!(fx.asks.is_empty() && fx.changes.is_empty());
    assert!(
        matches!(fx.outs.as_slice(), [crate::Out::NotOpened(f, faraday_kernel::feature::UnlockAnswer::Ended)] if *f == FileId::minted(1)),
        "the import is told it was refused"
    );
    assert_eq!(state.pass.secret().as_str(), "mine");
    assert!(!state.imported);
}

/// The state of an unlock the boot import started and that is still asking for the free memory.
fn import_try(view: &TestView) -> State {
    let mut state = State::new();
    let _ = seen(VaultUnlock::update(
        &mut state,
        brought_in("abc", view),
        &view.ctx(),
    ));
    assert!(state.busy() && state.imported);
    state
}

fn told_ended(fx: &faraday_app_test::Seen<Msg, crate::Out>) -> bool {
    matches!(
        fx.outs.iter().find(|o| matches!(o, crate::Out::NotOpened(..))),
        Some(crate::Out::NotOpened(f, faraday_kernel::feature::UnlockAnswer::Ended)) if *f == FileId::minted(1)
    )
}

/// Invariant: a stick arriving while the import's unlock is still reading ends the try and tells the import, with the stick named as the reason.
/// Regression: the stick ended the press and the import stayed on "Unlocking" until Cancel, which also dropped the vault from its offer.
/// Owner: app
#[test]
fn a_stick_arriving_during_the_imports_unlock_tells_the_import() {
    let view = ready_view();
    let mut state = import_try(&view);
    let stick = TestView::device()
        .with_selftest_passed()
        .with_sticks(vec![a_stick()]);
    let fx = seen(VaultUnlock::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &stick.ctx(),
    ));
    assert!(matches!(
        fx.outs.as_slice(),
        [crate::Out::NotOpened(f, faraday_kernel::feature::UnlockAnswer::Refused(faraday_kernel::feature::UnlockWhy::RemoveFirst))] if *f == FileId::minted(1)
    ));
}

/// Invariant: leaving the page while the import's unlock is under way tells the import.
/// Regression: the page was left and the import stayed on "Unlocking" for a try nobody would answer.
/// Owner: app
#[test]
fn leaving_the_page_during_the_imports_unlock_tells_the_import() {
    let view = ready_view();
    let mut state = import_try(&view);
    let fx = seen(VaultUnlock::notice(&mut state, &Notice::Left, &view.ctx()));
    assert!(told_ended(&fx));
}

/// Invariant: Back on the page while the import's unlock is under way tells the import and leaves.
/// Regression: Back cleared the page without an answer and the import stayed on "Unlocking".
/// Owner: app
#[test]
fn back_during_the_imports_unlock_tells_the_import() {
    let view = ready_view();
    let mut state = import_try(&view);
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::Back),
        &view.ctx(),
    ));
    assert!(told_ended(&fx));
    assert!(fx.outs.iter().any(|o| matches!(o, crate::Out::Left)));
}

/// Invariant: a lock that stops while the import's unlock is under way tells the import.
/// Regression: the stopped lock ended the press with no answer and the import stayed on "Unlocking".
/// Owner: app
#[test]
fn a_lock_that_stops_during_the_imports_unlock_tells_the_import() {
    let view = ready_view();
    let mut state = import_try(&view);
    let fx = seen(VaultUnlock::notice(
        &mut state,
        &Notice::LockStopped,
        &view.ctx(),
    ));
    assert!(told_ended(&fx));
}

/// Invariant: a vault just made, picked while the import's unlock job runs, ends that try and tells the import.
/// Regression: the made vault's pick forgot the try was the import's, so the import stayed on "Unlocking" and a lock that stopped later told it nothing.
/// Owner: app
#[test]
fn a_made_vault_picked_over_the_imports_unlock_job_tells_the_import() {
    let view = ready_view();
    let mut state = import_try(&view);
    state.stage = Stage::Job;
    state.running = Some((1, FileId::minted(1)));
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Open(Open {
            file: FileId::minted(2),
            name: Text::of("new.kdbx"),
            made: true,
            parts: None,
            waits: false,
        }),
        &view.ctx(),
    ));
    assert!(told_ended(&fx));
}

/// Invariant: a lock that stops while a job runs with no press under way ends the wait, so Unlock can be pressed again.
/// Regression: the stop ended only a press under way; the stopped job's answer never came, and Unlock stayed busy until the page was left.
/// Owner: app
#[test]
fn a_lock_that_stops_with_a_job_and_no_press_ends_the_wait() {
    let view = ready_view();
    let mut state = picked(true);
    state.running = Some((1, FileId::minted(1)));
    assert!(state.stage == Stage::Idle && state.busy());
    let _ = seen(VaultUnlock::notice(
        &mut state,
        &Notice::LockStopped,
        &view.ctx(),
    ));
    assert!(!state.busy());
}

/// A Practice view with the self-test passed, as Faraday Demo's Unlock shows.
fn practice_view() -> TestView {
    TestView::demo().with_selftest_passed()
}

/// The aids Unlock hands in `view` while it is in `state`: `(label, offered)` of each.
fn aids_of(state: &State, view: &TestView) -> Vec<faraday_organisms::Offered<Press>> {
    use faraday_present::Present;
    view.showing(|v, show| {
        let model = VaultUnlock::present(state, v, show);
        let aids = VaultUnlock::aids(&model, v, show);
        aids.buttons().iter().map(|a| a.offered.clone()).collect()
    })
}

/// Invariant: Practice's Use faraday is Unlock's own press: live while the field is empty, and while an unlock is under way drawn refused (never live), as every press but Back is.
/// Regression: The aid was offered as a plain yes, so a live control stood in the strip that did nothing while the unlock ran.
/// Owner: app
#[test]
fn use_faraday_is_refused_while_an_unlock_is_under_way() {
    let view = practice_view();
    let state = picked(false);
    assert!(
        matches!(
            aids_of(&state, &view).as_slice(),
            [faraday_organisms::Offered::Yes(Press::UseFaraday)]
        ),
        "the aid stands live on an empty field"
    );
    let mut busy = State::new();
    let cx = view.ctx();
    let _ = seen(VaultUnlock::update(
        &mut busy,
        brought_in("abc", &view),
        &cx,
    ));
    assert!(busy.busy());
    assert!(
        matches!(
            aids_of(&busy, &view).as_slice(),
            [faraday_organisms::Offered::Refused(Press::UseFaraday, _)]
        ),
        "the aid is drawn refused while busy, never live"
    );
}

/// Invariant: A Use faraday press fills the sample passphrase only in Practice and only with a vault picked; anywhere else the field stays empty.
/// Regression: A stale press filled a field outside Practice, or on a page with no vault, leaving a passphrase where none was asked.
/// Owner: app
#[test]
fn use_faraday_fills_only_in_practice_with_a_vault_picked() {
    let press = |state: &mut State, view: &TestView| {
        let cx = view.ctx();
        let _ = seen(VaultUnlock::update(
            state,
            Msg::Press(Press::UseFaraday),
            &cx,
        ));
    };
    let practice = practice_view();
    let mut state = picked(false);
    press(&mut state, &practice);
    assert_eq!(state.pass.secret().as_str(), pass::SAMPLE);
    let mut state = picked(false);
    press(&mut state, &ready_view());
    assert_eq!(state.pass.secret().as_str(), "", "not Practice");
    let mut state = State::new();
    press(&mut state, &practice);
    assert_eq!(state.pass.secret().as_str(), "", "no vault picked");
}
