//! The vault composite's answers to the changes it is given.

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::{self, Change, Close, Put};
use faraday_kernel::{AnyChange, ChangeId, Done, Feature};
use faraday_text::Text;
use faraday_vault::Record;

use crate::{Msg, State, Vaults};

fn start(view: &TestView) -> State {
    let mut carried = faraday_kernel::Carried::empty();
    Vaults::start(&mut carried, &view.ctx()).0
}

/// Invariant: the runtime's Close at a lock is answered at once with Done, whatever Create holds, so a lock runs to its end.
/// Regression: a lock waited at the seal for a vault owner that never answered, and the session's keys stayed.
/// Owner: app
#[test]
fn a_close_is_answered_at_once_with_a_form_open() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = start(&view);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::List(faraday_vault_list::Msg::Press(
            faraday_vault_list::Press::Create,
        )),
        &cx,
    ));
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close { seal: true })),
        ),
        &cx,
    ));
    assert_eq!(fx.dones.len(), 1);
    assert!(matches!(
        fx.dones[0].1,
        Done::Vaults(vaults::Done::Close(()))
    ));
}

/// Invariant: a record put with no vault open is answered once, refused as no vault.
/// Regression: a Put got no answer and the secrets flow waited for it forever.
/// Owner: app
#[test]
fn a_put_with_no_vault_open_is_refused_once() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = start(&view);
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Put(Put {
                vault: None,
                record: Record::new(0),
            })),
        ),
        &cx,
    ));
    assert_eq!(fx.dones.len(), 1);
    assert!(matches!(
        fx.dones[0].1,
        Done::Vaults(vaults::Done::Put(Err(vaults::PutRefusal::NoVault)))
    ));
}

/// Invariant: a vault Unlock opened is kept open and a lock closes it and wipes the key a made vault held; nothing is open afterwards.
/// Regression: an opened vault, or the key file's key of a made one, survived a lock because the store was not marked for the wipe.
/// Owner: app
#[test]
fn a_lock_closes_every_open_vault() {
    use faraday_kernel::{AtLock, FileId};
    use faraday_keys::job::StretchJob;
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let file = made_file();
    let stretched =
        StretchJob::open(file, SecretText::of("abc")).run(faraday_app_test::test_compute());
    let opened = faraday_vault_unlock::Opened {
        stretched,
        file: FileId::minted(1),
        name: Text::of("a.kdbx"),
        key_file: Some(FileId::minted(2)),
    };
    // (The key file's removal from Files is a change the owner serves: the vault composite's own test of it is not written.)
    let key = crate::update::keep(&mut state, opened).ok().flatten();
    assert_eq!(key, Some(FileId::minted(2)));
    assert_eq!(state.open.each().len(), 1);
    assert_eq!(state.summaries.all().len(), 1);
    state
        .open
        .store
        .hold_made_parts(faraday_keys::UnlockParts::read(Some(&[7; 32])).ok());
    assert!(state.open.store.has_made_parts());
    assert!(state.holds().kept);
    state.at_lock();
    assert!(!state.open.is_open());
    assert!(!state.open.store.has_made_parts());
    assert!(!state.holds().kept);
}

/// Invariant: a vault made is remembered by its file's digest and handed to Unlock to be unlocked once with its passphrase, the form of a vault just made.
/// Regression: Out::Made was dropped, so a new vault was never unlocked once (F301).
/// Owner: app
#[test]
fn a_made_vault_is_unlocked_once() {
    use faraday_kernel::FileId;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let made = faraday_vault_list::Made {
        name: Text::of("a.kdbx"),
        file: FileId::minted(1),
        id: [1; 16],
        sha: [5; 32],
        parts: None,
    };
    let _ = seen(Vaults::update(&mut state, Msg::Made(Box::new(made)), &cx));
    let pick = state.unlock.picked().cloned();
    assert!(pick.is_some_and(|p| p.made && p.name.as_str() == "a.kdbx"));
    assert_eq!(state.summaries.all()[0].copies, vec![[5; 32]]);
}

/// Invariant: the same vault from a second copy is refused naming the one open, and only the first stays open.
/// Regression: a second copy of an open vault was kept beside the first, with its records and key held twice.
/// Owner: app
#[test]
fn the_same_vault_from_another_copy_is_refused() {
    use faraday_kernel::FileId;
    use faraday_keys::job::StretchJob;
    use faraday_text::secret::SecretText;
    use faraday_vault_unlock::Problem;
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let file = made_file();
    let opened = |name: &str, id: u32| faraday_vault_unlock::Opened {
        stretched: StretchJob::open(file.clone(), SecretText::of("abc"))
            .run(faraday_app_test::test_compute()),
        file: FileId::minted(id),
        name: Text::of(name),
        key_file: None,
    };
    assert!(crate::update::keep(&mut state, opened("a.kdbx", 1)).is_ok());
    let again = crate::update::keep(&mut state, opened("copy.kdbx", 2));
    assert!(matches!(
        again,
        Err(Problem::AlreadyOpen { label, file }) if label.as_str() == "a.kdbx" && file.as_str() == "a.kdbx"
    ));
    assert_eq!(state.open.each().len(), 1);
    assert_eq!(state.summaries.all().len(), 1);
    assert!(state.open.store.vault_id(state.open.each()[0].id).is_some());
}

/// Invariant: a vault Unlock kept ends on its contents page, View contents on a vault already open shows it again instead of asking for its passphrase, and a lock leaves no page and no current vault.
/// Regression: an opened vault showed the list again with no way into its records, or View contents asked a second passphrase of a vault already open.
/// Owner: app
#[test]
fn an_opened_vault_shows_its_contents_and_a_lock_ends_them() {
    use faraday_kernel::{AtLock, FileId};
    use faraday_keys::job::StretchJob;
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = faraday_vault_unlock::Opened {
        stretched: StretchJob::open(made_file(), SecretText::of("abc"))
            .run(faraday_app_test::test_compute()),
        file: FileId::minted(1),
        name: Text::of("a.kdbx"),
        key_file: None,
    };
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened)),
        &cx,
    ));
    assert!(state.contents.is_up());
    assert_eq!(
        vaults::Read::current(&state),
        state.open.each().first().map(|o| o.id)
    );
    // Back leaves the page; opening the same file shows it, with no Unlock between.
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Press(
            faraday_vault_contents::Press::Back,
        )),
        &cx,
    ));
    assert!(!state.contents.is_up());
    let _ = seen(Vaults::update(
        &mut state,
        Msg::OpenFile(FileId::minted(1), Text::of("a.kdbx")),
        &cx,
    ));
    assert!(state.contents.is_up() && state.unlock.picked().is_none());
    state.at_lock();
    assert!(!state.contents.is_up());
    assert!(vaults::Read::current(&state).is_none());
}

/// Invariant: View contents shows the vault opened from that very file, and another file of the same name goes to Unlock.
/// Regression: View contents on a different vault's file of the same name showed the open vault's records under it.
/// Owner: app
#[test]
fn view_contents_matches_the_file_the_vault_was_opened_from() {
    use faraday_kernel::FileId;
    use faraday_keys::job::StretchJob;
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = faraday_vault_unlock::Opened {
        stretched: StretchJob::open(made_file(), SecretText::of("abc"))
            .run(faraday_app_test::test_compute()),
        file: FileId::minted(1),
        name: Text::of("a.kdbx"),
        key_file: None,
    };
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened)),
        &cx,
    ));
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Press(
            faraday_vault_contents::Press::Back,
        )),
        &cx,
    ));
    let _ = seen(Vaults::update(
        &mut state,
        Msg::OpenFile(FileId::minted(2), Text::of("a.kdbx")),
        &cx,
    ));
    assert!(!state.contents.is_up() && state.unlock.picked().is_some());
}

/// A Light vault, made for the tests that open one.
fn made_file() -> Vec<u8> {
    use faraday_crypto::Zeroizing;
    use faraday_keys::job::StretchJob;
    use faraday_keys::vault::SEAL_RANDOM_LEN;
    use faraday_text::secret::SecretText;
    StretchJob::make(
        [7; 16],
        Text::of("t"),
        faraday_vault::Cost {
            memory_kib: 64 * 1024,
            passes: 3,
            lanes: faraday_vault::file::LANES,
        },
        SecretText::of("abc"),
        Zeroizing::new([9; SEAL_RANDOM_LEN]),
        None,
    )
    .run(faraday_app_test::test_compute())
    .into_made()
    .unwrap_or_default()
}
