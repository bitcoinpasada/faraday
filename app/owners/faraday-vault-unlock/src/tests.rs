//! Unlock: what refuses it and in which order, that the passphrase checked is the passphrase
//! used, what a lock or a page left wipes, and what a stale answer does.

use std::sync::OnceLock;

use faraday_app_test::{TestView, seen, test_compute};
use faraday_crypto::Zeroizing;
use faraday_kernel::{AtLock, Feature, FileId, Notice};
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
    TestView::device().with_selftest_passed()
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
    // `change!`, still `todo!()`: the step is tested up to it.)
    assert!(crate::update::begin(&mut state, Some(4096), &cx).is_some_and(|r| r.is_ok()));
    assert_eq!(state.pass.secret().as_str(), "abc");
    assert_eq!(
        state.pending.phrase.as_ref().map(SecretText::as_str),
        Some("abc")
    );
    assert_eq!(state.stage, Stage::Vault);
}

/// Invariant: an empty key file is refused naming it, after the passphrase and before the memory, and nothing the press read stays.
/// Regression: a key file refused left the passphrase's copy or the vault's bytes held.
/// Owner: app
#[test]
fn a_refused_key_file_names_it_and_holds_nothing() {
    let view = ready_view();
    let mut state = picked(false);
    let cx = view.ctx();
    let _ = seen(VaultUnlock::update(
        &mut state,
        Msg::Press(Press::KeyPick(FileId::minted(2), Text::of("k.key"))),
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
        Some(Problem::KeyFile(crate::KeyFault::Empty, name)) if name.as_str() == "k.key"
    ));
    assert!(state.pending.phrase.is_none() && state.held.vault.is_none());
    assert!(!state.busy());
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
    state.held.parts = faraday_keys::UnlockParts::read(None).ok();
    state.made_parts.0 = faraday_keys::UnlockParts::read(None).ok();
    assert!(state.holds_a_secret());
    state.at_lock();
    assert!(!state.holds_a_secret());
    assert!(!state.holds_made_parts());
}

/// Invariant: leaving the page drops the passphrase, its copy, the key file chosen and the pick, and a job's answer after it is dropped with nothing kept.
/// Regression: a vault opened, or a key kept, after the person left Unlock.
/// Owner: app
#[test]
fn a_page_left_keeps_nothing_and_a_stale_answer_is_dropped() {
    let view = ready_view();
    let mut state = picked(true);
    typed(&mut state, "abc", &view);
    let cx = view.ctx();
    state.pending.phrase = Some(SecretText::of("abc"));
    state.running = Some(FileId::minted(1));
    state.stage = Stage::Job;
    let _ = seen(VaultUnlock::notice(&mut state, &Notice::Left, &cx));
    assert!(!state.holds_a_secret());
    assert!(state.picked().is_none());
    let stretched =
        StretchJob::open(vault_file().clone(), SecretText::of("abc")).run(test_compute());
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Opened(Box::new(stretched)),
        &cx,
    ));
    assert!(fx.outs.is_empty());
    assert!(!state.holds_a_secret() && !state.busy());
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
        state.running = Some(FileId::minted(1));
        let stretched =
            StretchJob::open(vault_file().clone(), SecretText::of(phrase)).run(test_compute());
        let fx = seen(VaultUnlock::update(
            &mut state,
            Msg::Opened(Box::new(stretched)),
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

/// Invariant: a stick put in while the job ran refuses the answer, and the vault just made keeps its key for another try.
/// Regression: the key file of a made vault was used up by an unlock a stick refused.
/// Owner: app
#[test]
fn a_stick_put_in_meanwhile_refuses_the_answer() {
    let info = faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(Text::of("s")),
        label: Text::of("s"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    };
    let stick = TestView::device()
        .with_selftest_passed()
        .with_sticks(vec![info]);
    let cx = stick.ctx();
    let mut state = picked(true);
    state.stage = Stage::Job;
    state.running = Some(FileId::minted(1));
    let stretched =
        StretchJob::open(vault_file().clone(), SecretText::of("abc")).run(test_compute());
    let fx = seen(VaultUnlock::update(
        &mut state,
        Msg::Opened(Box::new(stretched)),
        &cx,
    ));
    assert!(fx.outs.is_empty());
    assert!(matches!(state.problem, Some(Problem::RemoveFirst)));
}
