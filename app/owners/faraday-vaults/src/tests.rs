//! The vault composite's answers to the changes it is given.

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::{self, Change, Close, Put};
use faraday_kernel::{AnyChange, ChangeId, Done, Feature};
use faraday_text::Text;
use faraday_vault::Record;

use crate::{Msg, State, Vaults};

mod add_file;
mod backup_keeps;
mod backup_plan;
mod copy_every;
mod dice_entry;
mod file_asked;
mod flow_create;
mod flow_unlock;
mod hand_tick;
mod let_go;
mod memory_free;
mod moved_first;
mod names_written;
mod plan_seals;
mod put_every;
mod save_panel;
mod sealed_at_lock;
mod setup_code;
mod stick_gate;
mod stopped_lock;
mod unlock_waits;
mod wallet_copy;

pub(crate) fn start(view: &TestView) -> State {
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
            AnyChange::Vaults(Change::Close(Close {
                seal: true,
                idle: false,
            })),
        ),
        &cx,
    ));
    assert_eq!(fx.dones.len(), 1);
    assert!(matches!(
        fx.dones[0].1,
        Done::Vaults(vaults::Done::Close(vaults::Closed::All))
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
                also: false,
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
        sha: None,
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

/// Invariant: a vault made with a key file hands that key file's key to Unlock with it, so the one unlock that follows Create opens with the passphrase alone, and a vault made without one hands none.
/// Regression: The vault just made lost the key file it was made with, so the first unlock straight after Create read "wrong passphrase" (main c5bcd5b03).
/// Owner: app
#[test]
fn a_vault_made_with_a_key_file_unlocks_once_with_it() {
    use faraday_kernel::FileId;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let made = |parts| faraday_vault_list::Made {
        name: Text::of("a.kdbx"),
        file: FileId::minted(1),
        id: [1; 16],
        sha: [5; 32],
        parts,
    };
    let mut state = start(&view);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Made(Box::new(made(
            faraday_keys::UnlockParts::read(Some(&[7; 32])).ok(),
        ))),
        &cx,
    ));
    assert!(state.unlock.holds_made_parts());
    let mut plain = start(&view);
    let _ = seen(Vaults::update(
        &mut plain,
        Msg::Made(Box::new(made(None))),
        &cx,
    ));
    assert!(!plain.unlock.holds_made_parts());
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
        sha: None,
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
        sha: None,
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
        sha: None,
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

/// What Unlock hands over for a vault file made for the test.
pub(crate) fn opened_of(name: &str, vault: u8, file: u32) -> faraday_vault_unlock::Opened {
    use faraday_kernel::FileId;
    use faraday_keys::job::StretchJob;
    use faraday_text::secret::SecretText;
    let stretched = StretchJob::open(made_file_of(vault), SecretText::of("abc"))
        .run(faraday_app_test::test_compute());
    faraday_vault_unlock::Opened {
        stretched,
        file: FileId::minted(file),
        name: Text::of(name),
        key_file: None,
        sha: None,
    }
}

/// The file of vault `id` sealed as it stands in `state`, opened again as Unlock hands it over.
pub(crate) fn reopened(
    state: &mut State,
    id: faraday_keys::vault::VaultId,
    name: &str,
    file: u32,
) -> faraday_vault_unlock::Opened {
    use faraday_keys::job::StretchJob;
    use faraday_text::secret::SecretText;
    let sealed = state
        .open
        .store
        .seal_job(
            id,
            &[9; faraday_keys::vault::SEAL_RANDOM_LEN],
            &[0; 16 * 64],
            None,
        )
        .map(|job| job.run(faraday_app_test::test_compute()))
        .and_then(|s| s.into_file().ok())
        .unwrap_or_else(|| unreachable!());
    faraday_vault_unlock::Opened {
        stretched: StretchJob::open(sealed, SecretText::of("abc"))
            .run(faraday_app_test::test_compute()),
        file: faraday_kernel::FileId::minted(file),
        name: faraday_text::Text::of(name),
        key_file: None,
        sha: None,
    }
}

/// An open vault the composite keeps, from a file made for the test.
fn kept_open(state: &mut State, name: &str) -> faraday_keys::vault::VaultId {
    kept_open_of(state, name, 7, 1)
}

/// Another vault file of its own identifier, kept open beside the first.
pub(crate) fn kept_open_for_tests(
    state: &mut State,
    name: &str,
    vault: u8,
    file: u32,
) -> faraday_keys::vault::VaultId {
    kept_open_of(state, name, vault, file)
}

fn kept_open_of(
    state: &mut State,
    name: &str,
    vault: u8,
    file: u32,
) -> faraday_keys::vault::VaultId {
    assert!(crate::update::keep(state, opened_of(name, vault, file)).is_ok());
    state
        .open
        .each()
        .last()
        .map(|o| o.id)
        .unwrap_or_else(|| unreachable!())
}

/// Invariant: an open vault with changes is what a lock asks about first, an unchanged one is not, and after the lock nothing of it is held.
/// Regression: the Lock sheet never asked about a vault with unsealed changes (the open-vault case read as false), so a Lock lost them without a word.
/// Owner: app
#[test]
fn a_vault_with_changes_asks_first_and_a_lock_leaves_nothing() {
    use faraday_kernel::AtLock;
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    assert!(state.holds().kept);
    assert!(state.holds().asks_first.is_empty());
    // An edit asks, and taken back it does not; a new passphrase asks on its own.
    state.open.edited(id);
    assert!(!state.holds().asks_first.is_empty());
    state.open.taken_back(id);
    assert!(state.holds().asks_first.is_empty());
    assert!(state.open.store.set_passphrase(id, SecretText::of("new")));
    assert!(!state.holds().asks_first.is_empty());
    state.at_lock();
    assert!(!state.open.is_open());
    assert!(state.open.store.vault_id(id).is_none());
    assert!(!state.holds().any());
}

/// Invariant: a Lock without saving while the seals wait for randomness (no seed) lets the changed vault go where its seal cannot be made, answers the runtime's Close at once, and carries what was lost.
/// Regression: Close waited for a seal that could never be drawn, so the lock never finished, or the vault was let go without a try.
/// Owner: app
#[test]
fn a_close_without_sealing_closes_every_vault_and_is_answered_at_once() {
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    assert!(state.open.store.set_passphrase(id, SecretText::of("new")));
    // The device is not seeded, so the seals wait: the Lock sheet read says so, and every changed
    // vault may be let go.
    state.open.edited(id);
    let _ = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time),
        &cx,
    ));
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close {
                seal: false,
                idle: false,
            })),
        ),
        &cx,
    ));
    assert_eq!(fx.dones.len(), 1);
    assert!(fx.changes.is_empty() && fx.jobs.is_empty());
    let mut carried = faraday_kernel::Carried::empty();
    Vaults::carry(&mut state, &mut carried);
    let lock = carried.take::<faraday_vault_seal::Outcomes>(faraday_vault_seal::SEALED);
    assert!(lock.is_some_and(|o| o.lost()));
}

/// Invariant: an idle lock of a device with no seed lets a changed vault go and the Locked sheet's read says so as no randomness (`no_seed`), not as a vault that did not fit (`lost`).
/// Regression: the unseeded idle lock was read as a lost vault, and the Locked sheet said its changes did not fit.
/// Owner: app
#[test]
fn an_idle_lock_with_no_seed_reads_as_no_randomness_and_not_as_lost() {
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    assert!(state.open.store.set_passphrase(id, SecretText::of("new")));
    state.open.edited(id);
    let _ = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time),
        &cx,
    ));
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close {
                seal: true,
                idle: true,
            })),
        ),
        &cx,
    ));
    // The next build reads what the lock did.
    let mut carried = faraday_kernel::Carried::empty();
    Vaults::carry(&mut state, &mut carried);
    let next = Vaults::start(&mut carried, &cx).0;
    let last = vaults::Read::last_seal(&next);
    assert!(last.no_seed && !last.lost, "{last:?}");
}

/// Invariant: a lock that lets a changed vault go unsealed removes the `.keyx` made for it from the Outbox when the lock is answered, and leaves a chosen key file in Files.
/// Regression: a vault let go at a lock stayed open until the wipe, so its made `.keyx` stayed in the Outbox and went to a stick beside a vault it does not open.
/// Owner: app
#[test]
fn a_lock_that_lets_a_vault_go_removes_its_made_keyx() {
    use faraday_kernel::session::Change as SessionChange;
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed().with_outbox_file();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    assert!(state.open.store.set_passphrase(id, SecretText::of("new")));
    state.open.edited(id);
    state.open.key_files = vec![pending(&state, id, 0, true), pending(&state, id, 8, false)];
    let _ = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time),
        &cx,
    ));
    // Not seeded: the seal waits for randomness and the Lock without saving lets the vault go.
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close {
                seal: false,
                idle: false,
            })),
        ),
        &cx,
    ));
    assert_eq!(fx.dones.len(), 1);
    let removed: Vec<_> = fx
        .changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c) {
            (AnyChange::Session(SessionChange::RemoveFile(r)), _) => Some(r.0),
            _ => None,
        })
        .collect();
    assert_eq!(removed, [faraday_kernel::FileId::minted(0)]);
    assert!(state.open.key_files.is_empty());
}

/// A Light vault, made for the tests that open one.
fn made_file() -> Vec<u8> {
    made_file_of(7)
}

/// A Light vault of its own identifier.
fn made_file_of(id: u8) -> Vec<u8> {
    use faraday_crypto::Zeroizing;
    use faraday_keys::job::StretchJob;
    use faraday_keys::vault::SEAL_RANDOM_LEN;
    use faraday_text::secret::SecretText;
    StretchJob::make(
        [id; 16],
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

/// Invariant: a lock the person asked for that cannot seal a changed vault (no seed) leaves it open with its changes, answers the runtime's Close as stopped with a note naming the vault, and the Lock sheet's holds still say the vault asks.
/// Regression: the vault owner closed the vault and answered Close as done, so the lock went on and wiped changes with no word on screen.
/// Owner: app
#[test]
fn a_close_that_cannot_seal_is_answered_as_stopped_and_keeps_the_vault() {
    use faraday_kernel::AtLock;
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    assert!(state.open.store.set_passphrase(id, SecretText::of("new")));
    let fx = seen(Vaults::update(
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
    assert_eq!(fx.dones.len(), 1);
    assert!(matches!(
        fx.dones[0].1,
        Done::Vaults(vaults::Done::Close(vaults::Closed::Stopped))
    ));
    assert_eq!(fx.notes.len(), 1);
    assert!(state.open.is_open() && state.open.store.vault_id(id).is_some());
    assert!(!state.holds().asks_first.is_empty());
}

/// Invariant: the Lock sheet reads, never works out, what a sealing Lock cannot seal: a vault past the ceiling is named by the name it shows (its label) with its overflow once a wall second has passed after its edit, and the answers its seal draws are counted.
/// Regression: the sheet could not name a vault that would not fit, so a sealing Lock was offered where only Lock without sealing keeps the person's choice honest.
/// Owner: app
#[test]
fn the_lock_sheet_reads_the_vault_that_will_not_fit() {
    use faraday_kernel::vaults::Read;
    use faraday_kernel::{FactsChanged, Notice};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let _ = seen(Vaults::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
    assert!(state.lock_blocks().is_empty() && state.seal_answers() == 0);
    state.open.edited(id);
    state.open.store.lower_limit(1);
    let _ = seen(Vaults::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
    assert_eq!(state.lock_blocks().len(), 1);
    assert_eq!(state.lock_blocks()[0].name.as_str(), "t");
    assert!(state.lock_blocks()[0].over.is_some_and(|n| n > 0));
    assert_eq!(
        state.seal_answers(),
        faraday_keys::vault::SEAL_RANDOM_LEN.div_ceil(32)
    );
}

/// Invariant: the vault owner reads which open vault holds each session wallet (by its descriptor) and key (by its words), once a wall second has passed after the change, and a record deleted from the vault is no longer said to be kept there.
/// Regression: a wallet whose record was deleted from its vault still read as kept in it, and every key loaded from a vault read as kept nowhere else.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "test: a key's record is made to be put into a vault, which keeps it"
)]
fn the_open_vaults_say_which_wallets_and_keys_they_still_hold() {
    use faraday_kernel::vaults::{KeptOf, Read};
    use faraday_kernel::{FactsChanged, Notice};
    use faraday_keys::{Part, Reveal};
    use faraday_vault::records::{field, kind};
    let seed = faraday_testkit::test_seeds()[0];
    let kit = faraday_testkit::kits()[0].clone();
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(seed)
        .with_loaded_wallet(kit.clone());
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let held = |state: &mut State| {
        let _ = seen(Vaults::notice(
            state,
            &Notice::Facts(FactsChanged::Time),
            &cx,
        ));
        state
            .kept_in()
            .iter()
            .map(|k| (k.of, k.vault.as_str().to_owned()))
            .collect::<Vec<_>>()
    };
    assert!(held(&mut state).is_empty());
    let key = cx
        .view
        .session
        .keys()
        .key_record(
            cx.compute,
            0,
            None,
            false,
            &[],
            Reveal::VaultEntry(Part::Words),
        )
        .expect("the key's record");
    let key_at = state.open.store.insert(id, key.release()).expect("room");
    let wallet = Record::new(kind::WALLET).with(field::WALLET, kit.descriptor.as_bytes());
    let wallet_at = state.open.store.insert(id, wallet).expect("room");
    let wallet_id = cx.view.session.wallets()[0].id;
    let key_id = cx.view.session.keys().info(0).expect("the key").id;
    assert_eq!(
        held(&mut state),
        vec![
            (KeptOf::Wallet(wallet_id), "t".to_owned()),
            (KeptOf::Key(key_id), "t".to_owned()),
        ]
    );
    // The records deleted from the vault: nothing is kept there any more.
    assert!(state.open.store.remove(id, wallet_at));
    assert_eq!(
        held(&mut state),
        vec![(KeptOf::Key(key_id), "t".to_owned())]
    );
    assert!(state.open.store.remove(id, key_at));
    assert!(held(&mut state).is_empty());
}

/// Invariant: a record deleted on a vault's contents page is no longer said to be kept there, nor the vault's edit unsealed, as soon as the delete is answered, not at the next wall second.
/// Regression: the Lock card read "in {vault}" for a record already taken out until the next second's tick.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "test: a key's record is made to be put into a vault, which keeps it"
)]
fn a_delete_on_the_contents_page_reaches_the_read_at_once() {
    use faraday_kernel::vaults::Read;
    use faraday_kernel::{FactsChanged, Notice};
    use faraday_keys::{Part, Reveal};
    let seed = faraday_testkit::test_seeds()[0];
    let view = TestView::device().with_selftest_passed().with_key(seed);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let key = cx
        .view
        .session
        .keys()
        .key_record(
            cx.compute,
            0,
            None,
            false,
            &[],
            Reveal::VaultEntry(Part::Words),
        )
        .expect("the key's record");
    let at = state.open.store.insert(id, key.release()).expect("room");
    let _ = seen(Vaults::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
    assert_eq!(state.kept_in().len(), 1);
    assert!(state.unsealed().is_empty());
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Edit(id, Box::new(faraday_vault_contents::Edit::Delete(at))),
        &cx,
    ));
    assert!(state.kept_in().is_empty());
    // The vault now holds a change a power off would lose.
    assert_eq!(state.unsealed().len(), 1);
}

/// A wall second told to the vault owner and every job it started for the vaults' keys run to its
/// answer, as the runtime does: the vault of each answer, in the order they came.
fn read_keys(state: &mut State, cx: &faraday_kernel::Ctx<'_>) -> Vec<faraday_keys::vault::VaultId> {
    use faraday_kernel::{FactsChanged, Notice};
    let mut answered = Vec::new();
    let mut jobs = seen(Vaults::notice(
        state,
        &Notice::Facts(FactsChanged::Time),
        cx,
    ))
    .jobs;
    while let Some(job) = jobs.pop() {
        let (kind, msg) = faraday_app_test::work(job);
        assert_eq!(kind, crate::keys_read::KEYS_READ);
        if let Msg::KeysRead(vault, ..) = &msg {
            answered.push(*vault);
        }
        jobs.extend(seen(Vaults::update(state, msg, cx)).jobs);
    }
    answered
}

/// Invariant: an edit of one open vault works out that vault's key fingerprints again and no other's, and Convert's read has them only once the job answers.
/// Regression: the vault owner read every open vault's keys, a PBKDF2 for each key record, on the root thread at each edit.
/// Owner: app
#[test]
fn an_edit_of_one_vault_reads_only_its_keys_again_and_in_a_job() {
    use faraday_kernel::vaults::Read;
    use faraday_vault::Record;
    use faraday_vault::records::{field, kind, words_payload};
    const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open(&mut state, "a.kdbx");
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    const OTHER: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
    let key = |words: &str| {
        let Ok(m) =
            faraday_keys::words::parse(cx.compute, faraday_bip::bip39::Language::English, words)
        else {
            panic!("the words parse")
        };
        Record::new(kind::KEY).with(field::KEY, &words_payload(&m))
    };
    state.open.store.insert(a, key(WORDS)).expect("room");
    state.open.store.insert(b, key(WORDS)).expect("room");
    // Nothing is read until the job answers.
    assert!(state.vault_keys().is_empty());
    let first = read_keys(&mut state, &cx);
    assert_eq!(first.len(), 2);
    assert!(first.contains(&a) && first.contains(&b));
    assert!(state.vault_keys().iter().all(|v| v.keys.len() == 1));
    // Nothing changed: nothing is read again.
    assert!(read_keys(&mut state, &cx).is_empty());
    // An edit of the first vault: only its keys are worked out again, and the read is the old one
    // until the job answers.
    state.open.store.insert(a, key(OTHER)).expect("room");
    state.open.edited(a);
    let jobs = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time),
        &cx,
    ))
    .jobs;
    assert_eq!(jobs.len(), 1);
    let of = |state: &State, id| {
        state
            .vault_keys()
            .iter()
            .find(|v| v.vault == id)
            .map(|v| v.keys.len())
    };
    assert_eq!(of(&state, a), Some(1));
    let (_, msg) = faraday_app_test::work(jobs.into_iter().next().expect("the job"));
    assert!(matches!(&msg, Msg::KeysRead(v, ..) if *v == a));
    let next = seen(Vaults::update(&mut state, msg, &cx));
    assert!(next.jobs.is_empty());
    assert_eq!(of(&state, a), Some(2));
    assert_eq!(of(&state, b), Some(1));
}

/// Invariant: the read of an open vault's keys names a key as a session wallet's only where it is that wallet's key at the wallet's path, not where the wallet names its fingerprint over another key; a wallet that comes after the read is matched without the vault changing, and once.
/// Regression: a vault's key was taken as the wallet's by its four-byte fingerprint alone.
/// Owner: app
#[test]
fn a_vaults_key_is_matched_with_the_wallets_whole_key() {
    use faraday_kernel::vaults::Read;
    use faraday_vault::records::{field, kind, words_payload};
    let kits = faraday_testkit::kits();
    let key_at = |descriptor: &str, i: usize| {
        let after = descriptor.split(']').nth(i + 1).expect("a key");
        after.split('/').next().unwrap_or_default().to_owned()
    };
    let mine = kits[1].clone();
    // A wallet that names the same fingerprint over another key.
    let mut other = mine.clone();
    other.id = "other";
    other.descriptor = mine.descriptor.replace(
        &key_at(&mine.descriptor, 0),
        &key_at(&kits[0].descriptor, 1),
    );
    assert_ne!(mine.descriptor, other.descriptor);

    let none = TestView::demo().with_selftest_passed();
    let mut state = start(&none);
    let vault = kept_open(&mut state, "t.kdbx");
    let Ok(words) = faraday_keys::words::parse(
        faraday_app_test::test_compute(),
        faraday_bip::bip39::Language::English,
        faraday_testkit::test_seeds()[0].words,
    ) else {
        panic!("the words parse")
    };
    let record = Record::new(kind::KEY).with(field::KEY, &words_payload(&words));
    state.open.store.insert(vault, record).expect("room");
    assert_eq!(read_keys(&mut state, &none.ctx()), vec![vault]);
    assert!(state.vault_keys()[0].wallet_keys.is_empty());

    let view = TestView::demo()
        .with_selftest_passed()
        .with_loaded_wallet(mine)
        .with_loaded_wallet(other);
    let cx = view.ctx();
    assert_eq!(read_keys(&mut state, &cx), vec![vault]);
    let record = state.vault_keys()[0].keys[0].record;
    let wallets = cx.view.session.wallets();
    assert_eq!(wallets.len(), 2);
    assert_eq!(
        wallets[0].policy.keys()[0].fingerprint(),
        wallets[1].policy.keys()[0].fingerprint(),
        "both name the fingerprint"
    );
    assert_eq!(
        state.vault_keys()[0].wallet_keys,
        vec![(record, wallets[0].id)]
    );
    assert!(read_keys(&mut state, &cx).is_empty(), "matched once");
}

/// Invariant: the vault owner tells the parts when a vault's key read lands, by `Changed::Keys` and not `Edited`, and a lock that stopped lets the read start again.
/// Regression: Convert never learned that the read had landed, and a stopped lock left the read out for good.
/// Owner: app
#[test]
fn a_landed_read_is_told_and_a_stopped_lock_reads_again() {
    use faraday_kernel::vaults::Changed as Vaults_;
    use faraday_kernel::{FactsChanged, Notice, Top, shared::Changed};
    use faraday_vault::Record;
    use faraday_vault::records::{field, kind, words_payload};
    const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open(&mut state, "a.kdbx");
    let Ok(m) =
        faraday_keys::words::parse(cx.compute, faraday_bip::bip39::Language::English, WORDS)
    else {
        panic!("the words parse")
    };
    state
        .open
        .store
        .insert(
            a,
            Record::new(kind::KEY).with(field::KEY, &words_payload(&m)),
        )
        .expect("room");
    let time = Notice::Facts(FactsChanged::Time);
    let job = seen(Vaults::notice(&mut state, &time, &cx))
        .jobs
        .pop()
        .expect("the read starts");
    // A read out is not started twice.
    assert!(seen(Vaults::notice(&mut state, &time, &cx)).jobs.is_empty());
    // A lock stopped the job: it never answers, and the read starts again.
    drop(job);
    let again = seen(Vaults::notice(&mut state, &Notice::LockStopped, &cx));
    assert_eq!(again.jobs.len(), 1);
    let (_, msg) = faraday_app_test::work(again.jobs.into_iter().next().expect("the job"));
    let landed = seen(Vaults::update(&mut state, msg, &cx));
    assert!(
        landed
            .outs
            .iter()
            .any(|o| matches!(o, Top::Shared(Changed::Vaults(Vaults_::Keys(v))) if *v == a)),
        "the landed read is told"
    );
    assert!(
        !landed
            .outs
            .iter()
            .any(|o| matches!(o, Top::Shared(Changed::Vaults(Vaults_::Edited(_)))))
    );
}

/// Invariant: a passphrase kept alone in one open vault changes the fingerprint a key record of another open vault loads as, and the other vault is read again for it.
/// Regression: the other vault's version did not move, so its key stayed read as the bare key and Convert listed a fingerprint the load refused.
/// Owner: app
#[test]
fn a_passphrase_kept_in_another_vault_reads_the_key_again() {
    use faraday_kernel::vaults::Read;
    use faraday_vault::Record;
    use faraday_vault::records::{field, kind, words_payload};
    const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open(&mut state, "a.kdbx");
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    let Ok(m) =
        faraday_keys::words::parse(cx.compute, faraday_bip::bip39::Language::English, WORDS)
    else {
        panic!("the words parse")
    };
    let made = |passphrase: &str| {
        let mut keys = faraday_keys::Keys::on(cx.view.session.keys().network(), true);
        keys.add_words_with(cx.compute, WORDS, passphrase, "", None)
            .expect("the words make a key")
    };
    let (bare, kept) = (made(""), made("x"));
    state
        .open
        .store
        .insert(
            a,
            Record::new(kind::KEY).with(field::KEY, &words_payload(&m)),
        )
        .expect("room");
    let _ = read_keys(&mut state, &cx);
    let of_a = |state: &State| {
        state
            .vault_keys()
            .iter()
            .find(|v| v.vault == a)
            .map(|v| v.keys.iter().map(|k| k.fingerprint).collect::<Vec<_>>())
    };
    assert_eq!(of_a(&state), Some(vec![bare]));
    state
        .open
        .store
        .insert(
            b,
            Record::new(kind::PASSPHRASE)
                .with(field::PASSPHRASE, b"x")
                .with(field::PASSPHRASE_KEY, &kept.0),
        )
        .expect("room");
    let answered = read_keys(&mut state, &cx);
    assert!(answered.contains(&a), "{answered:?}");
    assert_eq!(of_a(&state), Some(vec![kept]));
}

/// Invariant: the vault owner reads each open vault's name and the fingerprint each key record loads as, a passphrase kept alone in an open vault applied, so that the fingerprint read is the one the load makes.
/// Regression: A key whose passphrase is kept alone was read as the key without it, so Convert listed a fingerprint that loads as another key and the load was refused.
/// Owner: app
#[test]
fn the_open_vaults_say_which_fingerprint_each_key_record_loads_as() {
    use faraday_kernel::vaults::Read;
    use faraday_vault::Record;
    use faraday_vault::records::{field, kind, words_payload};
    const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let Ok(m) =
        faraday_keys::words::parse(cx.compute, faraday_bip::bip39::Language::English, WORDS)
    else {
        panic!("the words parse")
    };
    let made = |passphrase: &str| {
        let mut keys = faraday_keys::Keys::on(cx.view.session.keys().network(), true);
        keys.add_words_with(cx.compute, WORDS, passphrase, "", None)
            .expect("the words make a key")
    };
    let (bare, kept) = (made(""), made("x"));
    assert_ne!(bare, kept);
    let at = state
        .open
        .store
        .insert(
            id,
            Record::new(kind::KEY).with(field::KEY, &words_payload(&m)),
        )
        .expect("room");
    let read = |state: &mut State| {
        read_keys(state, &cx);
        state
            .vault_keys()
            .iter()
            .flat_map(|v| v.keys.iter().map(|k| (k.record, k.fingerprint)))
            .collect::<Vec<_>>()
    };
    assert_eq!(read(&mut state), vec![(at, bare)]);
    // The label the vault was made with, as the vault shows it.
    assert_eq!(state.vault_keys()[0].name.as_str(), "t");
    state
        .open
        .store
        .insert(
            id,
            Record::new(kind::PASSPHRASE)
                .with(field::PASSPHRASE, b"x")
                .with(field::PASSPHRASE_KEY, &kept.0),
        )
        .expect("room");
    assert_eq!(read(&mut state), vec![(at, kept)]);
}

/// Invariant: a key loaded with a BIP-39 passphrase is read as kept in a vault only where the vault's record stores that passphrase, not where it holds the words alone, while the same words with no passphrase are kept by that record.
/// Regression: a key whose passphrase the vault did not hold read as "in {vault}", and a lock wiped the only copy of it.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "test: a key's record is made to be put into a vault, which keeps it"
)]
fn a_key_with_a_passphrase_is_kept_only_where_the_vault_holds_its_passphrase() {
    use faraday_kernel::vaults::{KeptOf, Read};
    use faraday_kernel::{FactsChanged, Notice};
    use faraday_keys::{Part, Reveal};
    let seed = faraday_testkit::test_seeds()[0];
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(seed)
        .with_passphrase_key(0, "p");
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let key = cx
        .view
        .session
        .keys()
        .key_record(
            cx.compute,
            0,
            None,
            false,
            &[],
            Reveal::VaultEntry(Part::Words),
        )
        .expect("the key's record");
    state.open.store.insert(id, key.release()).expect("room");
    let _ = seen(Vaults::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
    let plain = cx.view.session.keys().info(0).expect("the key").id;
    let with_pass = cx.view.session.keys().info(1).expect("the key").id;
    let kept: Vec<_> = state.kept_in().iter().map(|k| k.of).collect();
    assert_eq!(kept, vec![KeptOf::Key(plain)]);
    assert!(!kept.contains(&KeptOf::Key(with_pass)));
    // A record that stores the passphrase too keeps the key that has it.
    let stored = cx
        .view
        .session
        .keys()
        .key_record(
            cx.compute,
            1,
            None,
            true,
            &[],
            Reveal::VaultEntry(Part::Words),
        )
        .expect("the key's record with its passphrase");
    state.open.store.insert(id, stored.release()).expect("room");
    state.open.edited(id);
    let _ = seen(Vaults::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
    let kept: Vec<_> = state.kept_in().iter().map(|k| k.of).collect();
    assert!(kept.contains(&KeptOf::Key(with_pass)), "{kept:?}");
}

/// Invariant: An Electrum key loaded with an extension is kept in a vault that holds its master seed alone, which loads as the same key, and Vaults' pane marks it as in the vault.
/// Regression: The key read as kept nowhere else, so the Lock sheet warned that the lock loses it, and the pane marked it as its words alone.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "test: a key's record is made to be put into a vault, which keeps it"
)]
fn an_electrum_key_is_kept_where_the_vault_holds_its_seed_alone() {
    use faraday_kernel::vaults::{KeptOf, Read};
    use faraday_kernel::{FactsChanged, Notice};
    use faraday_keys::{Part, Reveal};
    let view = TestView::device().with_selftest_passed().with_electrum_key(
        "wild father tree among universe such mobile favorite target dynamic credit identify",
        "an extension",
    );
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let keys = cx.view.session.keys();
    let without = Reveal::VaultEntry(Part::Words);
    let seed = keys
        .key_record(cx.compute, 0, None, false, &[], without)
        .expect("the key's record");
    state.open.store.insert(id, seed.release()).expect("room");
    let _ = seen(Vaults::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
    let key = keys.info(0).expect("the key").id;
    let kept: Vec<_> = state.kept_in().iter().map(|k| k.of).collect();
    assert_eq!(kept, vec![KeptOf::Key(key)]);
    let marks: Vec<_> = state.marks.keys().map(|(_, _, mark, _)| mark).collect();
    assert_eq!(marks, vec![faraday_vault_list::VaultMark::InVault]);
}

/// Invariant: a vault whose last seal ran out of memory, changed by a new passphrase alone or by edits, is named by the Lock sheet with what it needs until the vault changes, and then is read again like any other.
/// Regression: after a memory stop the sheet named nothing and offered only the Lock that failed the same way every press.
/// Owner: app
#[test]
fn a_vault_short_of_memory_is_named_until_it_changes() {
    use faraday_kernel::vaults::Read;
    use faraday_kernel::{FactsChanged, Notice};
    use faraday_text::secret::SecretText;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    // Changed by a new passphrase alone: no record was edited.
    assert!(state.open.store.set_passphrase(id, SecretText::of("new")));
    // The seal stopped for memory; the composite takes it from the seal after the step.
    state.seal.ran_short(id, 900);
    super::update::remember_short(&mut state);
    let read = |state: &mut State| {
        let _ = seen(Vaults::notice(
            state,
            &Notice::Facts(FactsChanged::Time),
            &cx,
        ));
    };
    read(&mut state);
    assert_eq!(state.lock_blocks().len(), 1);
    assert_eq!(state.lock_blocks()[0].short, Some(900));
    assert!(state.lock_blocks()[0].over.is_none());
    assert!(state.open.named(id));
    // Changed again: the vault is as new, the shortfall is forgotten.
    assert!(state.open.store.set_passphrase(id, SecretText::of("newer")));
    read(&mut state);
    assert!(state.lock_blocks().is_empty());
}

/// Invariant: a lock that stops after it sealed and closed a vault leaves no page for it: the contents page lists only the vaults still open and shows none the store has closed.
/// Regression: the page kept listing the sealed vault, open and empty, and a save went to a vault the store no longer held.
/// Owner: app
#[test]
fn a_stopped_lock_leaves_no_page_for_a_vault_it_sealed_and_closed() {
    use faraday_kernel::{FileId, Notice};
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
        sha: None,
    };
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened)),
        &cx,
    ));
    let id = state.open.each()[0].id;
    assert_eq!(state.contents.listed(), [id]);
    // The seal closed it in the store.
    state.open.store.close(id);
    let _ = state.open.sync();
    let _ = seen(Vaults::notice(&mut state, &Notice::LockStopped, &cx));
    assert!(state.contents.listed().is_empty());
    assert!(!state.contents.is_up() && vaults::Read::current(&state).is_none());
}

/// Invariant: a Lock without saving after a stop for memory still seals the vault the sheet named, and the other changed vault: both are drawn for in turn and neither is let go unsealed.
/// Regression: Lock without saving closed the named vault without a try, so a vault that now fitted in the memory free lost its changes.
/// Owner: app
#[test]
fn a_lock_without_saving_still_seals_the_vaults_the_sheet_named() {
    use faraday_kernel::{FactsChanged, Notice};
    use faraday_text::secret::SecretText;
    let view = TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_answers(faraday_kernel::session::ANSWER_POOL);
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open(&mut state, "a.kdbx");
    assert!(state.open.store.set_passphrase(a, SecretText::of("new")));
    // A second vault, from a second file.
    let second = faraday_vault_unlock::Opened {
        stretched: faraday_keys::job::StretchJob::open(made_file_of(8), SecretText::of("abc"))
            .run(faraday_app_test::test_compute()),
        file: faraday_kernel::FileId::minted(2),
        name: Text::of("b.kdbx"),
        key_file: None,
        sha: None,
    };
    assert!(crate::update::keep(&mut state, second).is_ok());
    let b = state.open.each()[1].id;
    state.open.edited(b);
    state.seal.ran_short(a, 900);
    super::update::remember_short(&mut state);
    let _ = seen(Vaults::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close {
                seal: false,
                idle: false,
            })),
        ),
        &cx,
    ));
    assert!(state.open.store.vault_id(a).is_some());
    assert!(state.open.store.vault_id(b).is_some());
    assert!(fx.dones.is_empty() && fx.changes.is_empty());
    // What is free is read first, and holds the seal: the first is drawn for.
    let draws = fx.asks.into_iter().map(|ask| {
        let told = faraday_app_test::answer(ask, faraday_port::Answer::Memory(Some(4000)));
        let fx = seen(Vaults::update(&mut state, told, &cx));
        assert!(fx.dones.is_empty());
        fx.changes.len()
    });
    assert_eq!(draws.sum::<usize>(), 1);
}

/// Runs `msg` and every message it sends the composite, as the runtime does.
fn drive(state: &mut State, msg: Msg, cx: &faraday_kernel::Ctx<'_>) {
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        queue.extend(fx.thens);
    }
}

pub(crate) fn contents(p: faraday_vault_contents::Press) -> Msg {
    Msg::Contents(faraday_vault_contents::Msg::Press(p))
}

fn typed(state: &mut State, text: &str, cx: &faraday_kernel::Ctx<'_>) {
    for c in text.chars() {
        drive(
            state,
            Msg::Contents(faraday_vault_contents::Msg::Key(
                faraday_port::event::Key::Char(c),
            )),
            cx,
        );
    }
}

/// Invariant: an entry saved, edited and deleted from the contents page is made in the store the composite holds and counts the vault as changed, so a lock asks first and seals it; an entry refused counts nothing; the page reads the open vaults while the composite updates, though the runtime lends it the empty readers.
/// Regression: an edit of an open vault left it reading unchanged and a lock closed it unwritten, or the page saw no records in the composite and no form opened.
/// Owner: app
#[test]
fn an_edit_from_the_contents_page_counts_the_vault_changed_where_it_was_made() {
    use faraday_kernel::FileId;
    use faraday_keys::job::StretchJob;
    use faraday_text::secret::SecretText;
    use faraday_vault::records::{field, kind};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = faraday_vault_unlock::Opened {
        stretched: StretchJob::open(made_file(), SecretText::of("abc"))
            .run(faraday_app_test::test_compute()),
        file: FileId::minted(1),
        name: Text::of("a.kdbx"),
        key_file: None,
        sha: None,
    };
    drive(&mut state, Msg::Opened(Box::new(opened)), &cx);
    let id = state.open.each()[0].id;
    assert!(!state.open.changed(id));
    let first = state
        .open
        .store
        .insert(id, Record::new(kind::ENTRY).with(field::TITLE, b"Bank"));
    drive(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Refresh),
        &cx,
    );
    // The page opens the entry from the composite's own store: Edit, a letter, Save.
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Kind(2)),
        &cx,
    );
    let Some(first) = first else {
        panic!("inserted")
    };
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Item(first)),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Edit),
        &cx,
    );
    assert!(state.contents.form_is_up());
    typed(&mut state, "2", &cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::FormSave),
        &cx,
    );
    assert!(!state.contents.form_is_up());
    assert_eq!(
        state
            .open
            .store
            .records(id)
            .get(first)
            .and_then(|r| r.public_text(field::TITLE)),
        Some("Bank2")
    );
    assert!(state.open.changed(id) && state.open.each()[0].changes == 1);
    assert!(vaults::Read::open(&state).records(id).len() >= 2);
    // A new entry with no title is refused: the form stays and nothing is counted.
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::ItemBack),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Add),
        &cx,
    );
    assert!(state.contents.form_is_up());
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::FormSave),
        &cx,
    );
    assert!(state.contents.form_is_up());
    assert_eq!(state.open.each()[0].changes, 1);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::FormCancel),
        &cx,
    );
    // Delete is counted once, where it was made.
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Item(first)),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::HoldDelete),
        &cx,
    );
    assert_eq!(state.open.each()[0].changes, 2);
    assert!(state.open.store.records(id).get(first).is_none());
    // A change a lock would write: the vault asks first.
    assert!(!faraday_kernel::AtLock::holds(&state).asks_first.is_empty());
}

/// Two vaults open and shown on the contents page, the first with a mail entry the page has chosen.
pub(crate) fn two_vaults(
    view: &TestView,
    state: &mut State,
) -> (
    faraday_keys::vault::VaultId,
    faraday_keys::vault::VaultId,
    usize,
) {
    use faraday_kernel::FileId;
    use faraday_keys::job::StretchJob;
    use faraday_text::secret::SecretText;
    use faraday_vault::records::{field, kind};
    let cx = view.ctx();
    for (n, name) in [(7u8, "a.kdbx"), (8, "b.kdbx")] {
        let opened = faraday_vault_unlock::Opened {
            stretched: StretchJob::open(made_file_of(n), SecretText::of("abc"))
                .run(faraday_app_test::test_compute()),
            file: FileId::minted(u32::from(n)),
            name: Text::of(name),
            key_file: None,
            sha: None,
        };
        drive(state, Msg::Opened(Box::new(opened)), &cx);
    }
    let (a, b) = (state.open.each()[0].id, state.open.each()[1].id);
    let mail = state
        .open
        .store
        .insert(a, Record::new(kind::ENTRY).with(field::TITLE, b"Mail"))
        .unwrap_or(0);
    drive(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Refresh),
        &cx,
    );
    for p in [
        faraday_vault_contents::Press::Tab(0),
        faraday_vault_contents::Press::Kind(2),
        faraday_vault_contents::Press::Item(mail),
    ] {
        drive(state, contents(p), &cx);
    }
    (a, b, mail)
}

/// Invariant: a copy counts the target as changed and not the original, a move counts both, and a move whose removal fails (the original is being sealed) keeps the item in both vaults and counts the target alone.
/// Regression: a move counted a vault it had not changed or lost the item when its second half failed.
/// Owner: app
#[test]
fn a_copy_and_a_move_count_the_vaults_they_changed() {
    use faraday_vault_contents::Press as P;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let entries = |s: &State, id| {
        s.open
            .store
            .records(id)
            .of(faraday_vault::records::kind::ENTRY)
            .count()
    };
    // A copy.
    let mut state = start(&view);
    let (a, b, _) = two_vaults(&view, &mut state);
    for p in [P::CopyTo, P::CopyPick(0)] {
        drive(&mut state, contents(p), &cx);
    }
    let changes = |s: &State, id| {
        s.open
            .each()
            .iter()
            .find(|o| o.id == id)
            .map_or(0, |o| o.changes)
    };
    assert_eq!((changes(&state, a), changes(&state, b)), (0, 1));
    assert_eq!((entries(&state, a), entries(&state, b)), (1, 1));
    // A move: both counted, the original sealed after the target.
    let mut state = start(&view);
    let (a, b, _) = two_vaults(&view, &mut state);
    for p in [P::MoveTo, P::CopyPick(0), P::CopyGo] {
        drive(&mut state, contents(p), &cx);
    }
    assert_eq!((changes(&state, a), changes(&state, b)), (1, 1));
    assert_eq!((entries(&state, a), entries(&state, b)), (0, 1));
    assert_eq!(state.open.moved_order(vec![a, b]), vec![b, a]);
    // A move whose original begins to seal before the answer: the target has it, the original keeps it.
    let mut state = start(&view);
    let (a, b, _) = two_vaults(&view, &mut state);
    for p in [P::MoveTo, P::CopyPick(0)] {
        drive(&mut state, contents(p), &cx);
    }
    let job = state.open.store.seal_job(
        a,
        &[9; faraday_keys::vault::SEAL_RANDOM_LEN],
        &[0; 16 * 64],
        None,
    );
    assert!(job.is_some());
    drive(&mut state, contents(P::CopyGo), &cx);
    assert_eq!((changes(&state, a), changes(&state, b)), (0, 1));
    assert_eq!((entries(&state, a), entries(&state, b)), (1, 1));
    assert!(state.open.moved().is_empty());
}

/// Invariant: after a move, the Lock sheet names the original with the target it waits for; a Lock without saving seals the target first, and when the target is let go unsealed the original is let go with it and never sealed, so its last sealed file still holds the item.
/// Regression: the target was let go and the original sealed without the item, which was then in neither file.
/// Owner: app
#[test]
fn a_lock_without_saving_lets_the_original_go_with_its_target() {
    use faraday_kernel::vaults::Read;
    use faraday_kernel::{FactsChanged, Notice};
    use faraday_vault_contents::Press as P;
    let view = TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_answers(faraday_kernel::session::ANSWER_POOL);
    let cx = view.ctx();
    let mut state = start(&view);
    let (a, b, _) = two_vaults(&view, &mut state);
    for p in [P::MoveTo, P::CopyPick(0), P::CopyGo] {
        drive(&mut state, contents(p), &cx);
    }
    // The target's seal ran short of memory: it is named, and the original with it.
    state.seal.ran_short(b, 900);
    super::update::remember_short(&mut state);
    let _ = seen(Vaults::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
    let blocks = state.lock_blocks().to_vec();
    assert_eq!(blocks.len(), 2);
    let original = blocks.iter().find(|l| l.moved.is_some());
    assert!(original.is_some_and(|l| l.moved == Some(Text::of("t")) && !l.loses()));
    assert!(state.open.named(a) && state.open.named(b));
    // Lock without saving: the target is sealed first; its draw fails and it is let go.
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close {
                seal: false,
                idle: false,
            })),
        ),
        &cx,
    ));
    assert!(fx.dones.is_empty());
    assert!(faraday_vault_seal::is_sealing(&state.seal, b));
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Seal(faraday_vault_seal::Msg::Drawn(Err(
            faraday_kernel::session::NoRandomness::System,
        ))),
        &cx,
    ));
    assert!(!faraday_vault_seal::is_sealing(&state.seal, a));
    assert_eq!(fx.dones.len(), 1);
    assert!(state.open.store.vault_id(a).is_some());
}

/// Invariant: the end of Unlock or of Create, shown for an item waiting for a vault, is told to the contents page, which ends the wait.
/// Regression: Unlock's Back and the list's Leave were dropped here, so the wait outlived its screen.
/// Owner: app
#[test]
fn the_end_of_unlock_or_create_ends_the_wait_of_an_item() {
    use faraday_kernel::Route;
    let unlock = super::update::unlock_out(faraday_vault_unlock::Out::Left);
    let ended = |m: &Msg| matches!(m, Msg::Contents(faraday_vault_contents::Msg::Ended));
    assert!(matches!(unlock, Route::To(m) if ended(&m)));
    let Route::To(left) = super::update::list_out(faraday_vault_list::Out::Left) else {
        panic!("the list's Leave is dropped");
    };
    let view = TestView::device();
    let told = seen(Vaults::update(&mut start(&view), left, &view.ctx()));
    assert!(told.thens.iter().any(ended));
}

fn pending(
    state: &State,
    id: faraday_keys::vault::VaultId,
    n: u32,
    made: bool,
) -> crate::state::KeyPend {
    let o = state.open.each().iter().find(|o| o.id == id);
    crate::state::KeyPend {
        vault_id: o.map(|o| o.vault_id).unwrap_or_default(),
        vault_file: Text::of("a.kdbx"),
        file: faraday_kernel::FileId::minted(n),
        made,
    }
}

/// Invariant: a made key's `.keyx` stays in the Outbox once its vault is sealed and leaves it when the vault is let go unsealed, a chosen file leaves Files once the vault is sealed and stays when it is let go, and a vault still open keeps both.
/// Regression: a lock that let a vault go left a `.keyx` for a key no vault was written under, or a sealed vault's own `.keyx` was removed and the vault could not be opened.
/// Owner: app
#[test]
fn a_key_files_files_follow_the_seal_of_their_vault() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    for (sealed, expected) in [(true, 8), (false, 9)] {
        let id = kept_open(&mut state, "a.kdbx");
        state.open.key_files = vec![pending(&state, id, 9, true), pending(&state, id, 8, false)];
        // Open: both are kept.
        assert!(state.open.settle_keys(false, |_| sealed).is_empty());
        assert_eq!(state.open.key_files.len(), 2);
        // Closed: the file the seal's outcome does not need goes.
        state.open.store.close(id);
        let _ = state.open.sync();
        let gone = state
            .open
            .settle_keys(false, |file| sealed && file == "a.kdbx");
        assert_eq!(gone, [faraday_kernel::FileId::minted(expected)]);
        assert!(state.open.key_files.is_empty());
    }
}

/// Invariant: a new key file of a vault takes back the earlier made key's `.keyx` from the Outbox, a chosen file stays in Files, and a made key whose `.keyx` the person removed from the Outbox is taken back before the seal, so that the seal never writes a key with no document.
/// Regression: the old `.keyx` stayed in the Outbox beside the new one, or a seal wrote a key whose only copy had been deleted and the vault could not be opened (main f743e3c8d).
/// Owner: app
#[test]
fn a_new_key_file_replaces_the_old_and_a_deleted_keyx_takes_its_key_back() {
    use faraday_kernel::session::Change as SessionChange;
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    assert!(state.open.store.make_key_file(id, &[1; 32]));
    state.open.key_files = vec![pending(&state, id, 9, true)];
    // Another key file: the earlier `.keyx` leaves the Outbox.
    let fx = seen(Vaults::update(
        &mut state,
        Msg::KeyFile(1, id, Box::new(faraday_vault_contents::KeyEdit::Remove)),
        &cx,
    ));
    let mut removed = Vec::new();
    for c in fx.changes {
        if let (AnyChange::Session(SessionChange::RemoveFile(r)), _) = faraday_app_test::changed(c)
        {
            removed.push(r.0);
        }
    }
    assert_eq!(removed, [faraday_kernel::FileId::minted(9)]);
    assert!(state.open.key_files.is_empty());
    // A made key whose `.keyx` is no longer in the Outbox is taken back at the lock.
    assert!(state.open.store.make_key_file(id, &[2; 32]));
    // Its document is taken: the vault counts as changed, so the lock seals it, and a key taken
    // back is no change at all.
    let reveal = faraday_keys::session::Reveal::OutboxFile(faraday_keys::session::Part::KeyFile);
    assert!(state.open.store.key_file_document(id, reveal).is_some());
    assert!(state.open.store.rekeyed(id));
    state.open.key_files = vec![pending(&state, id, 10, true)];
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
    assert!(!state.open.store.key_file_made(id) && state.open.key_files.is_empty());
    assert!(!state.open.store.rekeyed(id));
}

/// Invariant: a second `Close` given while the first waits for a seal ends the lock: it is answered as closed, the vault being sealed and a changed one not met are told lost, an unchanged one closed, and the made key's `.keyx` no vault was written under leaves the Outbox.
/// Regression: a seal that never finished kept the lock waiting for ever (main 396702389), or the next build did not say that changes were lost.
/// Owner: app
#[test]
fn a_second_close_lets_go_every_vault_a_stuck_seal_holds() {
    use faraday_kernel::session::Change as SessionChange;
    use faraday_vault_seal::{How, Why};
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open(&mut state, "a.kdbx");
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    kept_open_for_tests(&mut state, "c.kdbx", 9, 3);
    state.open.edited(a);
    state.open.edited(b);
    let close = |n| {
        Msg::Given(
            ChangeId { generation: 0, n },
            AnyChange::Vaults(Change::Close(Close {
                seal: true,
                idle: false,
            })),
        )
    };
    let first = seen(Vaults::update(&mut state, close(1), &cx));
    assert!(first.dones.is_empty() && faraday_vault_seal::is_sealing(&state.seal, a));
    state.open.key_files = vec![pending(&state, a, 9, true)];
    let second = seen(Vaults::update(&mut state, close(2), &cx));
    let answered: Vec<u32> = second.dones.iter().map(|(id, _)| id.n).collect();
    assert_eq!(answered, [2]);
    let how: Vec<(&str, How)> = state
        .seal
        .outcomes()
        .iter()
        .map(|o| (o.name.as_str(), o.how))
        .collect();
    let lost = How::Lost(Why::Failed);
    assert!(how == [("a.kdbx", lost), ("b.kdbx", lost), ("c.kdbx", How::Closed)]);
    let removed = second.changes.into_iter().any(|c| {
        matches!(
            faraday_app_test::changed(c).0,
            AnyChange::Session(SessionChange::RemoveFile(r)) if r.0 == faraday_kernel::FileId::minted(9)
        )
    });
    assert!(removed, "the key file no vault was written under");
}

/// Invariant: the name the seal gave the file it wrote (the vault's own, or the first free `-2`, `-3` beside it) is recognised as the vault's, and another file's name is not.
/// Regression: a sealed vault whose file was written as `a-2.kdbx` was taken for one let go, and the `.keyx` it was sealed under was removed from the Outbox, so the vault could not be opened.
/// Owner: app
#[test]
fn the_seals_outcome_is_matched_to_the_vault_under_the_name_it_wrote() {
    use crate::state::written_as;
    assert!(written_as("a.kdbx", "a.kdbx") && written_as("A.kdbx", "a.KDBX"));
    assert!(written_as("a.kdbx", "a-2.kdbx") && written_as("a.kdbx", "a-17.kdbx"));
    assert!(!written_as("a.kdbx", "b-2.kdbx") && !written_as("a.kdbx", "a-x.kdbx"));
    assert!(!written_as("a.kdbx", "a-.kdbx") && !written_as("a.kdbx", "a2.kdbx"));
    assert!(!written_as("a.kdbx", "ab.kdbx") && !written_as("a.kdbx", "a-2.txt"));
}

/// The testkit's 2 of 3 wallet and a plan shape over its keys.
pub(crate) fn plan_wallet() -> (faraday_bip::policy::WalletPolicy, faraday_plan::Shape) {
    use faraday_plan::{Seed, Shape};
    let text = faraday_testkit::savings();
    let bare = text.split('#').next().unwrap_or_default().to_string();
    let policy =
        faraday_bip::policy::WalletPolicy::parse_any(faraday_app_test::test_compute(), &bare)
            .expect("a wallet");
    let mut fps = Vec::new();
    for f in policy.keys().iter().filter_map(|k| k.fingerprint()) {
        if !fps.contains(&f) {
            fps.push(f);
        }
    }
    let shape = Shape {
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
    };
    (policy, shape)
}

/// Invariant: a plan saved through the vault owner is written into the open vault that was current, the vault is counted changed, and a note added by the chart lands in the same record; each change is answered once.
/// Regression: the owner answered a plan change as a Put and wrote nothing, so no vault ever kept a plan, and a note never reached the record.
/// Owner: app
#[test]
fn a_plan_is_saved_and_noted_in_the_open_vault() {
    use faraday_kernel::vaults::{NoteEdit, Plan, PlanChange, PlanNotes, PlanSave};
    use faraday_vault::records::kind;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let (policy, shape) = plan_wallet();
    let answers = faraday_plan::Answers::defaults(&shape);
    let give = |state: &mut State, n: u32, change: PlanChange| {
        let fx = seen(Vaults::update(
            state,
            Msg::Given(
                ChangeId { generation: 0, n },
                AnyChange::Vaults(Change::Plan(Plan(Box::new(change)))),
            ),
            &cx,
        ));
        assert_eq!(fx.dones.len(), 1);
        matches!(fx.dones[0].1, Done::Vaults(vaults::Done::Plan(Ok(()))))
    };
    let plans = |state: &State| state.open.store.records(id).of(kind::PLAN).count();
    assert!(!state.open.changed(id));
    assert!(give(
        &mut state,
        1,
        PlanChange::Save(Box::new(PlanSave {
            wallet_text: policy.to_descriptor_checksummed().to_string(),
            policy: policy.clone(),
            held: Vec::new(),
            shape: shape.clone(),
            medium: String::from("USB sticks"),
            answers: answers.clone(),
            names: Vec::new(),
            notes: None,
            edits: Vec::new(),
            replaced: Vec::new(),
            flow: Vec::new(),
            left_out: Vec::new(),
        }))
    ));
    assert_eq!(plans(&state), 1);
    assert!(state.open.changed(id));
    assert!(give(
        &mut state,
        2,
        PlanChange::Notes(Box::new(PlanNotes {
            policy: policy.clone(),
            edit: NoteEdit::Holder([1, 2, 3, 4], Text::of("Alice")),
            plan: None,
        }))
    ));
    assert_eq!(plans(&state), 1);
    let held_note = state.open.store.records(id).of(kind::PLAN).any(|(_, r)| {
        r.public_all(faraday_vault::records::field::PLAN_NOTE)
            .any(|n| n.starts_with(b"holder 01020304"))
    });
    assert!(held_note);
}

/// Invariant: A plan saved with the answers keeping it in no vault, outside any flow, takes no vault's plan away; only the flow's vaults the answers leave out lose theirs.
/// Regression: Saving with no vault kept sent a Forget that deleted the wallet's plan, with its places' names and notes, from every open vault.
/// Owner: app
#[test]
fn a_plan_kept_in_no_vault_deletes_only_the_flows_left_out_vaults() {
    use faraday_kernel::vaults::{Plan, PlanChange, PlanSave};
    use faraday_vault::records::kind;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open(&mut state, "a.kdbx");
    let b = kept_open_of(&mut state, "b.kdbx", 8, 2);
    assert_ne!(a, b);
    let (policy, shape) = plan_wallet();
    let mut answers = faraday_plan::Answers::defaults(&shape);
    let save = |answers: &faraday_plan::Answers, left_out: Vec<_>, flow: Vec<_>| PlanSave {
        wallet_text: policy.to_descriptor_checksummed().to_string(),
        policy: policy.clone(),
        held: Vec::new(),
        shape: shape.clone(),
        medium: String::from("USB sticks"),
        answers: answers.clone(),
        names: Vec::new(),
        notes: None,
        edits: Vec::new(),
        replaced: Vec::new(),
        flow,
        left_out,
    };
    let give = |state: &mut State, n: u32, s: PlanSave| {
        let fx = seen(Vaults::update(
            state,
            Msg::Given(
                ChangeId { generation: 0, n },
                AnyChange::Vaults(Change::Plan(Plan(Box::new(PlanChange::Save(Box::new(s)))))),
            ),
            &cx,
        ));
        assert!(matches!(
            fx.dones[0].1,
            Done::Vaults(vaults::Done::Plan(Ok(())))
        ));
    };
    let plans = |state: &State, id| state.open.store.records(id).of(kind::PLAN).count();
    give(&mut state, 1, save(&answers, Vec::new(), vec![a, b]));
    assert_eq!((plans(&state, a), plans(&state, b)), (1, 1));
    // The answers keep the plan in no vault: with no flow's vault left out, nothing is deleted.
    answers.unkept = (0..answers.vaults_made(&shape).len().max(1)).collect();
    give(&mut state, 2, save(&answers, Vec::new(), Vec::new()));
    assert_eq!((plans(&state, a), plans(&state, b)), (1, 1));
    // The flow's vault left out loses its plan; the vault the flow keeps it in keeps its own.
    give(&mut state, 3, save(&answers, vec![b], vec![a]));
    assert_eq!((plans(&state, a), plans(&state, b)), (1, 0));
}

/// A plan save of `policy` with every field empty or default, for the tests that save one.
pub(crate) fn plan_save(
    policy: &faraday_bip::policy::WalletPolicy,
    shape: &faraday_plan::Shape,
    flow: Vec<faraday_keys::vault::VaultId>,
) -> faraday_kernel::vaults::PlanSave {
    faraday_kernel::vaults::PlanSave {
        wallet_text: policy.to_descriptor_checksummed().to_string(),
        policy: policy.clone(),
        held: Vec::new(),
        shape: shape.clone(),
        medium: String::from("USB sticks"),
        answers: faraday_plan::Answers::defaults(shape),
        names: Vec::new(),
        notes: None,
        edits: Vec::new(),
        replaced: Vec::new(),
        flow,
        left_out: Vec::new(),
    }
}

/// Invariant: a plan save into two open vaults where the second refuses (it is sealing) writes nothing into the first and counts neither vault changed, and the person is told it was refused.
/// Regression: each vault was written as it was checked, so a refusal at the second left the plan in the first and the two vaults disagreed.
/// Owner: app
#[test]
fn a_plan_save_one_vault_refuses_writes_no_other_vault() {
    use faraday_kernel::vaults::{Plan, PlanChange, PlanRefusal};
    use faraday_vault::records::kind;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open(&mut state, "a.kdbx");
    let b = kept_open_of(&mut state, "b.kdbx", 8, 2);
    let (policy, shape) = plan_wallet();
    let job = state.open.store.seal_job(
        b,
        &[9; faraday_keys::vault::SEAL_RANDOM_LEN],
        &[0; 16 * 64],
        None,
    );
    assert!(job.is_some());
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Plan(Plan(Box::new(PlanChange::Save(Box::new(
                plan_save(&policy, &shape, vec![a, b]),
            )))))),
        ),
        &cx,
    ));
    assert!(matches!(
        fx.dones[0].1,
        Done::Vaults(vaults::Done::Plan(Err(PlanRefusal::Unwritable)))
    ));
    let plans = |id| state.open.store.records(id).of(kind::PLAN).count();
    assert_eq!((plans(a), plans(b)), (0, 0));
    assert!(!state.open.changed(a) && !state.open.changed(b));
}

/// Invariant: a chart note given with the plan the chart shows, where no open vault keeps the wallet's plan, saves that plan into the current vault with the note in its record; the note alone is refused where no plan comes with it.
/// Regression: the note was refused for want of a kept plan, so a note on a wallet whose plan sat only in a Backups record was lost.
/// Owner: app
#[test]
fn a_chart_note_with_no_keeper_saves_the_plan_with_the_note() {
    use faraday_kernel::vaults::{NoteEdit, Plan, PlanChange, PlanNotes, PlanRefusal};
    use faraday_vault::records::{field, kind};
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let (policy, shape) = plan_wallet();
    let mut give = |plan: Option<Box<faraday_kernel::vaults::PlanSave>>, n: u32| {
        let change = PlanChange::Notes(Box::new(PlanNotes {
            policy: policy.clone(),
            edit: NoteEdit::Holder([1, 2, 3, 4], Text::of("Alice")),
            plan,
        }));
        let fx = seen(Vaults::update(
            &mut state,
            Msg::Given(
                ChangeId { generation: 0, n },
                AnyChange::Vaults(Change::Plan(Plan(Box::new(change)))),
            ),
            &cx,
        ));
        match &fx.dones[0].1 {
            Done::Vaults(vaults::Done::Plan(r)) => *r,
            _ => unreachable!(),
        }
    };
    assert_eq!(give(None, 1), Err(PlanRefusal::NoVault));
    assert_eq!(
        give(Some(Box::new(plan_save(&policy, &shape, Vec::new()))), 2),
        Ok(())
    );
    let noted = state.open.store.records(id).of(kind::PLAN).any(|(_, r)| {
        r.public_all(field::PLAN_NOTE)
            .any(|n| n.starts_with(b"holder 01020304"))
    });
    assert!(noted && state.open.changed(id));
}

/// Invariant: a chart note on a wallet whose only plan in the open vault is kept for its keys in the other order is refused as that, and the vault is left as it was.
/// Regression: A chart press on a plan kept only for the other key order did nothing visible (main c8ec28109).
/// Owner: app
#[test]
fn a_chart_note_on_a_plan_kept_for_the_other_key_order_is_refused() {
    use faraday_kernel::vaults::{NoteEdit, Plan, PlanChange, PlanNotes, PlanRefusal};
    use faraday_vault::records::kind;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let (policy, shape) = plan_wallet();
    let text = policy.to_descriptor_checksummed().to_string();
    let bare = text.split('#').next().unwrap_or_default();
    let inner = bare
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|t| t.strip_suffix("))"))
        .unwrap_or_default();
    let keys: Vec<&str> = inner.split(',').collect();
    assert_eq!(keys.len(), 3);
    let swapped = format!("wsh(sortedmulti(2,{},{},{}))", keys[2], keys[1], keys[0]);
    let other =
        faraday_bip::policy::WalletPolicy::parse_any(faraday_app_test::test_compute(), &swapped)
            .expect("the same wallet, its keys in the other order");
    let mut give = |change: PlanChange, n: u32| {
        let fx = seen(Vaults::update(
            &mut state,
            Msg::Given(
                ChangeId { generation: 0, n },
                AnyChange::Vaults(Change::Plan(Plan(Box::new(change)))),
            ),
            &cx,
        ));
        match &fx.dones[0].1 {
            Done::Vaults(vaults::Done::Plan(r)) => *r,
            _ => unreachable!(),
        }
    };
    let saved = give(
        PlanChange::Save(Box::new(plan_save(&policy, &shape, vec![id]))),
        1,
    );
    assert_eq!(saved, Ok(()));
    let noted = give(
        PlanChange::Notes(Box::new(PlanNotes {
            policy: other,
            edit: NoteEdit::Holder([1, 2, 3, 4], Text::of("Alice")),
            plan: None,
        })),
        2,
    );
    assert_eq!(noted, Err(PlanRefusal::OtherOrder));
    let kept = state.open.store.records(id).of(kind::PLAN).count();
    assert_eq!(kept, 1, "nothing was written");
}

/// Invariant: an open vault holding changes is named as unsealed at once after the edit, not only at the next wall second, so Power off right after a save or a note holds.
/// Regression: the unsealed vaults were read only on a wall second, a stopped lock or a contents edit, so a Power sheet drawn right after another save named none and took a plain press.
/// Owner: app
#[test]
fn an_edited_vault_is_unsealed_before_the_next_wall_second() {
    use faraday_kernel::vaults::Read;
    use faraday_kernel::{FactsChanged, Notice};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    assert!(state.unsealed().is_empty());
    state.open.edited(id);
    let _ = seen(Vaults::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Display),
        &cx,
    ));
    assert_eq!(state.unsealed().len(), 1);
    assert_eq!(state.unsealed()[0].as_str(), "t");
}

/// The names of the key files used, as the Delete sheet reads them from the composite.
fn used(state: &State) -> Vec<String> {
    use faraday_kernel::vaults::Read;
    state
        .key_files_used()
        .iter()
        .map(|t| t.as_str().to_owned())
        .collect()
}

/// Invariant: a file chosen as Unlock's key file is in the composite's key files used, which the Delete sheet reads, so deleting it from a stick takes a hold.
/// Regression: the composite answered an empty list (the kernel's default), so a key file used at Unlock was deleted from a stick by a tap.
/// Owner: app
#[test]
fn a_key_file_chosen_at_unlock_is_read_from_the_composite() {
    use faraday_kernel::{FileId, route};
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("k.bin", faraday_kernel::session::FileKind::Other);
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
    assert!(used(&state).is_empty());
    let pick = Msg::Unlock(faraday_vault_unlock::Msg::Press(
        faraday_vault_unlock::Press::KeyPick(FileId::minted(100), Text::of("k.bin")),
    ));
    let _ = seen(route::<Vaults>(&mut state, pick, &cx));
    assert_eq!(used(&state), ["k.bin"]);
}

/// Invariant: a file chosen as Create's key file is in the composite's key files used, so a vault created with key file `photo.jpg` takes a hold to delete `photo.jpg` from a stick.
/// Regression: Create's key file was recorded nowhere, and the vault's only key file was deleted from a stick by a tap.
/// Owner: app
#[test]
fn a_key_file_chosen_at_create_is_read_from_the_composite() {
    use faraday_kernel::FileId;
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("photo.jpg", faraday_kernel::session::FileKind::Other);
    let cx = view.ctx();
    let mut state = start(&view);
    let list = |p: faraday_vault_list::Press| Msg::List(p.into());
    drive(&mut state, list(faraday_vault_list::Press::Create), &cx);
    let chosen =
        faraday_vault_list::CreatePress::KeyFile(FileId::minted(100), Text::of("photo.jpg"));
    drive(
        &mut state,
        list(faraday_vault_list::Press::Flow(
            faraday_present::FlowPress::Own(chosen),
        )),
        &cx,
    );
    assert_eq!(used(&state), ["photo.jpg"]);
}

/// Invariant: a file chosen at an open vault's Choose a file is in the composite's key files used, so deleting it from a stick takes a hold.
/// Regression: an open vault's key file was recorded nowhere, and it was deleted from a stick by a tap.
/// Owner: app
#[test]
fn a_key_file_chosen_for_an_open_vault_is_read_from_the_composite() {
    use faraday_kernel::session::FileKind;
    use faraday_vault_contents::Press;
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("photo.jpg", FileKind::Key);
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = faraday_vault_unlock::Opened {
        stretched: faraday_keys::job::StretchJob::open(
            made_file(),
            faraday_text::secret::SecretText::of("abc"),
        )
        .run(faraday_app_test::test_compute()),
        file: faraday_kernel::FileId::minted(1),
        name: Text::of("a.kdbx"),
        key_file: None,
        sha: None,
    };
    drive(&mut state, Msg::Opened(Box::new(opened)), &cx);
    for p in [Press::More, Press::KeyAsk, Press::KeyChoose] {
        drive(&mut state, contents(p), &cx);
    }
    let file = faraday_kernel::FileId::minted(100);
    drive(
        &mut state,
        contents(Press::KeyPick(file, Text::of("photo.jpg"))),
        &cx,
    );
    assert_eq!(used(&state), ["photo.jpg"]);
}

/// Invariant: The `.keyx` of a made key is said to be pending only while its vault is open and sealing with the key still its own: not before the seal begins, not once the seal ended, not for another file or a chosen key file, and not once the vault is closed.
/// Regression: Nothing said which key file was pending, so Files let the only copy of a made key go while its vault sealed and the seal wrote a vault no file could open (`main`'s `outbox_may_remove`).
/// Owner: app
#[test]
fn a_made_keys_file_is_pending_only_while_its_vault_seals() {
    use faraday_kernel::vaults::Read;
    use faraday_kernel::{FileId, route};
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    assert!(state.open.store.make_key_file(id, &[1; 32]));
    state.open.key_files = vec![pending(&state, id, 9, true), pending(&state, id, 8, false)];
    let (made, chosen, other) = (FileId::minted(9), FileId::minted(8), FileId::minted(7));
    assert!(!Read::key_file_pending(&state, made), "not sealing yet");
    let job = state.open.store.seal_job(
        id,
        &[9; faraday_keys::vault::SEAL_RANDOM_LEN],
        &[0; 16 * 64],
        None,
    );
    assert!(job.is_some());
    assert!(Read::key_file_pending(&state, made));
    assert!(
        !Read::key_file_pending(&state, chosen),
        "a chosen file is not made"
    );
    assert!(!Read::key_file_pending(&state, other));
    state.open.store.seal_ended(id, false);
    assert!(!Read::key_file_pending(&state, made), "the seal ended");
    // Sealing again, the vault is let go: nothing is pending for a vault that is not open.
    let job = state.open.store.seal_job(
        id,
        &[9; faraday_keys::vault::SEAL_RANDOM_LEN],
        &[0; 16 * 64],
        None,
    );
    assert!(job.is_some());
    assert!(Read::key_file_pending(&state, made));
    let close = Msg::Given(
        ChangeId {
            generation: 0,
            n: 1,
        },
        AnyChange::Vaults(Change::Close(Close {
            seal: false,
            idle: false,
        })),
    );
    let _ = seen(route::<Vaults>(&mut state, close, &cx));
    assert!(!Read::key_file_pending(&state, made), "the vault is closed");
}

/// Invariant: A made key's `.keyx` is pending only for its own vault's seal: with two vaults open and only the first sealing, the second's key file is not pending, as `main`'s `outbox_may_remove` said.
/// Regression: Nothing held the vault match in `key_file_pending`, so a key file counted as pending for any open vault's seal and stayed listed when its own vault was not sealing.
/// Owner: app
#[test]
fn a_key_file_is_pending_for_its_own_vaults_seal_alone() {
    use faraday_kernel::FileId;
    use faraday_kernel::vaults::Read;
    let view = TestView::device().with_selftest_passed().with_seeded();
    let mut state = start(&view);
    let first = kept_open(&mut state, "a.kdbx");
    let second = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    assert!(state.open.store.make_key_file(first, &[1; 32]));
    assert!(state.open.store.make_key_file(second, &[2; 32]));
    state.open.key_files = vec![
        pending(&state, first, 9, true),
        pending(&state, second, 10, true),
    ];
    let job = state.open.store.seal_job(
        first,
        &[9; faraday_keys::vault::SEAL_RANDOM_LEN],
        &[0; 16 * 64],
        None,
    );
    assert!(job.is_some());
    assert!(Read::key_file_pending(&state, FileId::minted(9)));
    assert!(!Read::key_file_pending(&state, FileId::minted(10)));
}

fn put_note(state: &mut State, cx: &faraday_kernel::Ctx<'_>, n: u32) -> Option<vaults::Done> {
    use faraday_vault::records::{field, kind};
    let fx = seen(Vaults::update(
        state,
        Msg::Given(
            ChangeId { generation: 0, n },
            AnyChange::Vaults(Change::Put(Put {
                vault: None,
                record: Record::new(kind::NOTE).with(field::NOTE, b"child key"),
                also: false,
            })),
        ),
        cx,
    ));
    assert_eq!(fx.dones.len(), 1);
    match fx.dones.into_iter().next() {
        Some((_, Done::Vaults(done))) => Some(done),
        _ => None,
    }
}

/// Invariant: a record a feature saves while a vault is open is written into that vault and answered as saved, and the vault counts as changed so a lock seals it.
/// Regression: every Save into the open vault was answered "no vault", with a vault open, and nothing was written.
/// Owner: app
#[test]
fn a_save_with_a_vault_open_is_written_into_it() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let before = state.open.store.records(id).len();
    assert!(matches!(
        put_note(&mut state, &cx, 1),
        Some(vaults::Done::Put(Ok(())))
    ));
    assert_eq!(state.open.store.records(id).len(), before + 1);
    assert!(state.open.changed(id));
}

/// Invariant: a Save into a vault that has no room for the record is answered as full, never as no vault open, and writes nothing.
/// Regression: a full vault was worded as none open.
/// Owner: app
#[test]
fn a_save_into_a_full_vault_is_answered_full() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    state.open.store.lower_limit(1);
    let before = state.open.store.records(id).len();
    assert!(matches!(
        put_note(&mut state, &cx, 1),
        Some(vaults::Done::Put(Err(vaults::PutRefusal::NoRoom)))
    ));
    assert_eq!(state.open.store.records(id).len(), before);
}

/// Invariant: a key put into a full vault that already holds it is answered as held, so the person is not told to make room for a key that is safe.
/// Regression: a full vault answered "full" for a key it already held (main 6c130697a).
/// Owner: app
#[test]
fn a_key_a_full_vault_already_holds_is_answered_as_held() {
    use faraday_vault::records::kind;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let put = |state: &mut State, n| {
        let words = faraday_testkit::test_words("bacon");
        let seed =
            faraday_keys::words::parse(cx.compute, faraday_bip::bip39::Language::English, &words)
                .expect("a seed");
        let fx = seen(Vaults::update(
            state,
            Msg::Given(
                ChangeId { generation: 0, n },
                AnyChange::Vaults(Change::Put(Put {
                    vault: None,
                    record: Record::new(kind::KEY).with(
                        faraday_vault::records::field::KEY,
                        &faraday_vault::records::words_payload(&seed),
                    ),
                    also: false,
                })),
            ),
            &cx,
        ));
        match fx.dones.into_iter().next() {
            Some((_, Done::Vaults(vaults::Done::Put(said)))) => said,
            _ => panic!("a Put is answered"),
        }
    };
    assert!(put(&mut state, 1).is_ok());
    let before = state.open.store.records(id).len();
    state.open.store.lower_limit(1);
    assert_eq!(put(&mut state, 2), Err(vaults::PutRefusal::Holds));
    assert_eq!(state.open.store.records(id).len(), before);
}

/// Invariant: a saved Put tells the watchers its vault was edited, as every other write does, and a refused one tells them nothing.
/// Regression: a Put was written without the notice, so a silent payments label raise waiting on it was not sent again.
/// Owner: app
#[test]
fn a_saved_put_tells_the_watchers_the_vault_was_edited() {
    use faraday_vault::records::{field, kind};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let put = |state: &mut State, n| {
        seen(Vaults::update(
            state,
            Msg::Given(
                ChangeId { generation: 0, n },
                AnyChange::Vaults(Change::Put(Put {
                    vault: None,
                    record: Record::new(kind::NOTE).with(field::NOTE, b"child key"),
                    also: false,
                })),
            ),
            &cx,
        ))
    };
    let told = |fx: &faraday_app_test::Seen<Msg, crate::Out>| {
        fx.outs.iter().any(|o| {
            matches!(
                o,
                crate::Out::Shared(faraday_kernel::shared::Changed::Vaults(
                    vaults::Changed::Edited(v)
                )) if v == &id
            )
        })
    };
    assert!(told(&put(&mut state, 1)));
    state.open.store.lower_limit(1);
    assert!(!told(&put(&mut state, 2)));
}

/// Invariant: a Put arriving while a lock is sealing is refused, into a vault nobody changed too, so nothing is answered saved and then wiped.
/// Regression: an unchanged vault waiting in the lock's queue took a Put, the run closed it as unchanged and the lock wiped the record the feature had been told was saved.
/// Owner: app
#[test]
fn a_put_during_a_lock_is_refused_in_every_open_vault() {
    use faraday_vault::records::{field, kind};
    let view = TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_answers(faraday_kernel::session::ANSWER_POOL);
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open(&mut state, "a.kdbx");
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    state.open.edited(a);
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
    let before = state.open.store.records(b).len();
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 2,
            },
            AnyChange::Vaults(Change::Put(Put {
                vault: Some(b),
                record: Record::new(kind::NOTE).with(field::NOTE, b"child key"),
                also: false,
            })),
        ),
        &cx,
    ));
    assert!(matches!(
        fx.dones.first().map(|d| &d.1),
        Some(Done::Vaults(vaults::Done::Put(Err(
            vaults::PutRefusal::Unwritable
        ))))
    ));
    assert_eq!(state.open.store.records(b).len(), before);
}

/// A codex32 share record (set `name`, threshold 2, identifier `name`) of BIP-93's test vector 2;
/// the share of another set below is its A with the identifier changed to `cash` and the checksum
/// made again.
fn share_record(string: &[u8]) -> Record {
    use faraday_vault::records::{field, kind};
    Record::new(kind::CODEX32_SHARE)
        .with(field::CODEX32_STRING, string)
        .with(field::CODEX32_KEY, b"name")
}

const SHARE_A: &[u8] = b"ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
/// A second share of A's set as the vault keys sets (threshold, identifier, index and key): vector
/// 2's share A with one payload symbol changed and its checksum made again. BIP-93 has no second
/// vector of one index.
const SHARE_B: &[u8] = b"ms12namea320zyxwvutsrqpnmlkjhgfedcqsxfl8gepuntkw";

fn put_share(
    state: &mut State,
    cx: &faraday_kernel::Ctx<'_>,
    n: u32,
    record: Record,
    also: bool,
) -> Option<vaults::Done> {
    let fx = seen(Vaults::update(
        state,
        Msg::Given(
            ChangeId { generation: 0, n },
            AnyChange::Vaults(Change::Put(Put {
                vault: None,
                record,
                also,
            })),
        ),
        cx,
    ));
    match fx.dones.into_iter().next() {
        Some((_, Done::Vaults(done))) => Some(done),
        _ => None,
    }
}

/// Invariant: a Put of a codex32 share where the open vault already holds a share of the same set at the same index (the same threshold, identifier, share index and key) under another string is not written unasked: it is answered as to be asked first and the vault is unchanged.
/// Regression: `put_record` wrote it at once, where `main` asked the person before saving it beside the share it holds.
/// Owner: app
#[test]
fn a_share_of_a_held_set_is_not_written_unasked() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    assert!(matches!(
        put_share(&mut state, &cx, 1, share_record(SHARE_A), false),
        Some(vaults::Done::Put(Ok(())))
    ));
    let held = state.open.store.records(id).len();
    assert!(matches!(
        put_share(&mut state, &cx, 2, share_record(SHARE_B), false),
        Some(vaults::Done::Put(Err(vaults::PutRefusal::AsksFirst)))
    ));
    assert_eq!(state.open.store.records(id).len(), held);
}

/// Invariant: only a share of a set the vault holds is asked about: a share of another set, and the first share of a set into a vault with none of it, are written as any record.
/// Regression: the check asked for every codex32 share, or for none that was unrelated.
/// Owner: app
#[test]
fn an_unrelated_share_and_a_first_share_are_written() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let before = state.open.store.records(id).len();
    assert!(matches!(
        put_share(&mut state, &cx, 1, share_record(SHARE_A), false),
        Some(vaults::Done::Put(Ok(())))
    ));
    let other = Record::new(faraday_vault::records::kind::CODEX32_SHARE)
        .with(
            faraday_vault::records::field::CODEX32_STRING,
            b"ms12casha320zyxwvutsrqpnmlkjhgfedcaagwpqxa2qqc28",
        )
        .with(faraday_vault::records::field::CODEX32_KEY, b"name");
    assert!(matches!(
        put_share(&mut state, &cx, 2, other, false),
        Some(vaults::Done::Put(Ok(())))
    ));
    assert_eq!(state.open.store.records(id).len(), before + 2);
}

/// Invariant: after the person's yes the share is sent again with `also` and written once.
/// Regression: no way to send a share the vault asked about, so it could never be saved.
/// Owner: app
#[test]
fn a_share_sent_again_after_a_yes_is_written_once() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open(&mut state, "a.kdbx");
    let _ = put_share(&mut state, &cx, 1, share_record(SHARE_A), false);
    let held = state.open.store.records(id).len();
    assert!(matches!(
        put_share(&mut state, &cx, 2, share_record(SHARE_B), true),
        Some(vaults::Done::Put(Ok(())))
    ));
    assert_eq!(state.open.store.records(id).len(), held + 1);
}

/// Invariant: An open vault's contents say their press draws the system's randomness while the vault holds changes not yet sealed, and not while a form stands over the entry.
/// Regression: The small panel's menu offered no Add randomness before the seal of a changed vault drew its nonce.
/// Owner: app
#[test]
fn a_changed_vaults_contents_draw_at_their_press() {
    use faraday_vault::records::{field, kind};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    drive(
        &mut state,
        Msg::Opened(Box::new(opened_of("a.kdbx", 7, 1))),
        &cx,
    );
    let id = state.open.each()[0].id;
    let entry = state
        .open
        .store
        .insert(id, Record::new(kind::ENTRY).with(field::TITLE, b"Bank"))
        .expect("inserted");
    drive(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Refresh),
        &cx,
    );
    let draws = |state: &State| crate::to_the_frame(Some(state), true).3;
    assert!(!draws(&state), "nothing to seal");
    for press in [
        faraday_vault_contents::Press::Kind(2),
        faraday_vault_contents::Press::Item(entry),
        faraday_vault_contents::Press::Edit,
    ] {
        drive(&mut state, contents(press), &cx);
    }
    typed(&mut state, "2", &cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::FormSave),
        &cx,
    );
    assert!(draws(&state), "a change waits for its seal");
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Edit),
        &cx,
    );
    assert!(!draws(&state), "a form is up");
}
