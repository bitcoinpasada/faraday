//! The mark "backup pending" on a vault's key records: made before a seal, taken off by a copy that
//! covers the record's key, and at an unlock only in the file a lock of this session marked
//! (`main`'s `backup_hold_passphrases`).

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_kernel::session::{self, FileView, HoldOf, KeyView, WaitingItem, WalletView};
use faraday_kernel::shared::Changed;
use faraday_kernel::{Carried, Ctx, Edits, Feature, KeyId, Notice, WalletId, vaults};
use faraday_keys::Keys;
use faraday_keys::vault::VaultId;
use faraday_testkit::test_seeds;
use faraday_vault::Record;
use faraday_vault::records::{BACKUP_PENDING, field, kind, words_payload};

use super::{kept_open_for_tests, reopened, start};
use crate::pending::{Marks, before_seal, clear_for, opened};
use crate::{Out, State, Vaults};

/// The backup of a session's key, as the session says it.
#[derive(Clone, Copy, PartialEq)]
enum Backup {
    /// Made here, its copy not written.
    Waits,
    /// A backup flow keeps the hold.
    Flow,
    /// A copy is written since the app started.
    Copied,
    /// Typed in, nothing known of it.
    Typed,
}
use Backup::{Copied, Flow, Typed, Waits};

/// A session with the words of one seed under each passphrase given ("" for the words alone).
struct Words {
    keys: Keys,
    backups: Vec<Backup>,
}

impl Words {
    fn with(all: &[(&str, Backup)]) -> Words {
        let mut keys = Keys::on(Network::Mainnet, true);
        for (passphrase, _) in all {
            keys.add_words_with(test_compute(), test_seeds()[0].words, passphrase, "", None)
                .expect("the words make a key");
        }
        Words {
            keys,
            backups: all.iter().map(|(_, b)| *b).collect(),
        }
    }

    fn at(&self, id: KeyId) -> Option<usize> {
        (0..self.keys.len()).find(|n| KeyId::minted(*n as u32) == id)
    }
}

impl session::Read for Words {
    fn keys(&self) -> &Keys {
        &self.keys
    }
    fn key(&self, id: KeyId) -> Option<KeyView<'_>> {
        let n = self.at(id)?;
        let info = self.keys.info(n)?;
        Some(KeyView {
            fingerprint: info.fingerprint,
            name: &info.label,
            held: matches!(self.backups[n], Waits | Flow),
            sample: false,
            made_online: false,
        })
    }
    fn key_ids(&self) -> Vec<KeyId> {
        (0..self.keys.len())
            .map(|n| KeyId::minted(n as u32))
            .collect()
    }
    fn hold_is_stored(&self, id: KeyId) -> bool {
        self.at(id).is_some_and(|n| self.backups[n] == Waits)
    }
    fn hold_of(&self, key: faraday_keys::KeyId) -> HoldOf {
        let n = (0..self.keys.len()).find(|n| self.keys.info(*n).is_some_and(|k| k.id == key));
        n.map_or_else(HoldOf::default, |n| HoldOf {
            made_here: self.backups[n] == Waits,
            copied: self.backups[n] == Copied,
        })
    }
    fn wallets(&self) -> &[WalletView] {
        &[]
    }
    fn wallet(&self, _: WalletId) -> Option<&WalletView> {
        None
    }
    fn waiting(&self) -> &[WaitingItem] {
        &[]
    }
    fn inbox(&self) -> &[FileView] {
        &[]
    }
    fn outbox(&self) -> &[FileView] {
        &[]
    }
    fn seeded(&self) -> bool {
        true
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

fn lent<'a>(view: &'a TestView, session: &'a Words) -> Ctx<'a> {
    let mut cx = view.ctx();
    cx.view.session = session;
    cx
}

/// The seed's words in open vault `id`, with `passphrase` where there is one.
fn put(state: &mut State, id: VaultId, passphrase: Option<&str>, flags: u8) {
    let words = faraday_keys::words::parse(
        test_compute(),
        faraday_bip::bip39::Language::English,
        test_seeds()[0].words,
    );
    let words = words.unwrap_or_else(|_| panic!("the words parse"));
    let mut record = Record::new(kind::KEY).with(field::KEY, &words_payload(&words));
    if let Some(p) = passphrase {
        record = record.with(field::KEY_PASSPHRASE, p.as_bytes());
    }
    if flags != 0 {
        record = record.with(field::KEY_FLAGS, &[flags]);
    }
    assert!(state.open.store.insert(id, record).is_some());
}

/// Whether the vault's one key record says its backup is pending.
fn marked(state: &State, id: VaultId) -> bool {
    state
        .open
        .store
        .records(id)
        .of(kind::KEY)
        .any(|(_, r)| crate::pending::pending(r))
}

/// One vault open, with the words under `passphrase` and the flags given.
fn vault(view: &TestView, passphrase: Option<&str>, flags: u8) -> (State, VaultId) {
    let mut state = start(view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    put(&mut state, id, passphrase, flags);
    (state, id)
}

/// Invariant: Before a seal the record of a held key's words says its backup is pending, whichever passphrase it stores; not for a key a backup flow keeps, nor one that waits for none.
/// Regression: The vaults a finished backup sealed said its key waits, so the restored key never signed; or a passphrase made on words kept without it was marked nowhere and signed after a restart (main 1f9ca48db).
/// Owner: app
#[test]
fn a_seal_marks_the_words_of_a_key_that_waits_and_not_a_flows() {
    let view = TestView::device().with_selftest_passed();
    let cases = [
        (None, "", Waits, true),
        (None, "one", Waits, true),
        (Some("one"), "two", Waits, true),
        (None, "", Flow, false),
        (None, "", Copied, false),
        (None, "", Typed, false),
    ];
    for (stored, key, backup, want) in cases {
        let (mut state, id) = vault(&view, stored, 0);
        let session = Words::with(&[(key, backup)]);
        before_seal(&mut state, id, &lent(&view, &session));
        assert_eq!(marked(&state, id), want, "{stored:?} with {key:?}");
        let changed = state.open.each().iter().any(|o| o.changes > 0);
        assert_eq!(changed, want, "a vault marked anew is sealed");
    }
}

/// Invariant: A copy of a key takes the mark off a record it covers: one with no passphrase, or one that stores that key's own; not one that stores another passphrase, nor any while another passphrase of the words made here still waits.
/// Regression: The mark stayed on every record, or the copy of one passphrase took off the mark kept for another (main 1f9ca48db).
/// Owner: app
#[test]
fn a_copy_takes_the_mark_off_the_records_it_covers() {
    let view = TestView::device().with_selftest_passed();
    let copied = |stored: Option<&str>, keys: &[(&str, Backup)]| {
        let (mut state, id) = vault(&view, stored, BACKUP_PENDING);
        clear_for(
            &mut state,
            KeyId::minted(0),
            &lent(&view, &Words::with(keys)),
        );
        !marked(&state, id)
    };
    assert!(copied(None, &[("", Copied)]));
    assert!(copied(None, &[("one", Copied)]));
    assert!(copied(Some("one"), &[("one", Copied)]));
    assert!(!copied(Some("one"), &[("two", Copied)]));
    assert!(copied(Some("one"), &[("", Copied), ("one", Copied)]));
    assert!(!copied(None, &[("one", Copied), ("two", Waits)]));
    assert!(
        copied(None, &[("one", Flow), ("two", Flow)]),
        "the holds are the flows'"
    );
}

/// Invariant: A vault whose mark comes off as a backup flow takes a key's hold is told as edited, and one that had none is not.
/// Regression: The session was not told, so it went on holding another passphrase's key by the mark that was gone, and Lock and write sealed the vault as pending again.
/// Owner: app
#[test]
fn a_vault_whose_mark_comes_off_is_told() {
    let view = TestView::device().with_selftest_passed();
    for (flags, want) in [(BACKUP_PENDING, true), (0, false)] {
        let (mut state, id) = vault(&view, None, flags);
        let session = Words::with(&[("", Flow), ("two", Typed)]);
        let moved = Changed::Session(session::Changed::HeldByFlow(KeyId::minted(0)));
        let cx = lent(&view, &session);
        let fx = seen(Vaults::notice(&mut state, &Notice::Shared(&moved), &cx));
        let told = fx.outs.iter().any(
            |o| matches!(o, Out::Shared(Changed::Vaults(vaults::Changed::Edited(v))) if *v == id),
        );
        assert_eq!(told, want, "flags {flags}");
        assert!(!marked(&state, id));
    }
}

/// Invariant: A copy of a key takes its `held` line out of the plans in the open vaults, and no other line.
/// Regression: The line stayed, and a restored plan held a key whose backup was done.
/// Owner: app
#[test]
fn a_copy_takes_the_keys_line_out_of_the_plans() {
    let view = TestView::device().with_selftest_passed();
    let (mut state, id) = vault(&view, None, 0);
    let session = Words::with(&[("", Copied)]);
    let fp = session.keys.all().next().map(|k| k.fingerprint);
    let own = format!("held {}\n", fp.expect("the key"));
    let text = format!("places 1\n{own}held 01020304\n");
    let plan = Record::new(kind::PLAN).with(field::PLAN_ANSWERS, text.as_bytes());
    let at = state.open.store.insert(id, plan).expect("the plan is put");
    clear_for(&mut state, KeyId::minted(0), &lent(&view, &session));
    let records = state.open.store.records(id);
    let now = records
        .get(at)
        .and_then(|r| r.public_text(field::PLAN_ANSWERS));
    assert_eq!(now, Some("places 1\nheld 01020304\n"));
}

/// The marks of `from` as the next start reads them.
fn over_a_lock(from: &Marks) -> Marks {
    let mut carried = Carried::empty();
    from.carry(&mut carried);
    Marks::start(&mut carried)
}

/// The vault sealed while `before` held, its marks carried over a lock, and its file (or `other`,
/// another copy of it) open again, the unlock not read yet.
fn open_again(view: &TestView, flags: u8, before: &Words, same_file: bool) -> (State, VaultId) {
    let (state, id) = vault(view, None, flags);
    locked_and_opened(view, state, id, before, same_file)
}

/// [`open_again`] of the vault open in `state`.
fn locked_and_opened(
    view: &TestView,
    mut state: State,
    id: VaultId,
    before: &Words,
    same_file: bool,
) -> (State, VaultId) {
    before_seal(&mut state, id, &lent(view, before));
    assert!(marked(&state, id));
    let file = reopened(&mut state, id, "a.kdbx", 1);
    let mut next = start(view);
    assert!(crate::update::keep(&mut next, file).is_ok());
    let now = next.open.each().last().map(|o| o.id).expect("open again");
    let digest = next.open.store.opened_digest(now).expect("its digest");
    let written = if same_file { digest } else { [9; 32] };
    state.pending_marks.sealed(Some(id), written);
    next.pending_marks = over_a_lock(&state.pending_marks);
    (next, now)
}

/// [`open_again`], unlocked while `after` is the session. Whether the mark is still there.
fn unlocked(view: &TestView, flags: u8, before: &Words, after: &Words, same_file: bool) -> bool {
    let (mut next, now) = open_again(view, flags, before, same_file);
    opened(&mut next, now, &lent(view, after));
    marked(&next, now)
}

/// Invariant: At an unlock the mark comes off only in the very file a lock of this session marked, and only once every key it was marked for has its copy; a mark of an earlier session, or one in another copy of the vault, stays.
/// Regression: Any vault's mark came off once the key here had a copy, though it was kept for a passphrase that is not here; or none ever did, and a vault locked while the backup was written held its key for good (main 1f9ca48db).
/// Owner: app
#[test]
fn an_unlock_clears_only_this_sessions_mark_once_every_key_has_its_copy() {
    let view = TestView::device().with_selftest_passed();
    let one = Words::with(&[("one", Waits)]);
    let both = Words::with(&[("one", Waits), ("two", Waits)]);
    let done = Words::with(&[("one", Copied)]);
    let all_done = Words::with(&[("one", Copied), ("two", Copied)]);
    assert!(!unlocked(&view, 0, &one, &done, true));
    assert!(!unlocked(&view, 0, &both, &all_done, true));
    assert!(
        unlocked(&view, 0, &both, &done, true),
        "marked for a second key that has no copy"
    );
    assert!(
        unlocked(&view, BACKUP_PENDING, &one, &done, true),
        "marked in an earlier session too"
    );
    assert!(
        unlocked(&view, 0, &one, &done, false),
        "another copy of the vault"
    );
    let typed = Words::with(&[("one", Typed)]);
    assert!(unlocked(&view, 0, &one, &typed, true), "no copy");
}

/// Invariant: A vault closed with nothing written, or its changes lost, keeps its mark at the next unlock while another passphrase that waited as it closed has no copy, here or not; once that one has its copy too the mark comes off.
/// Regression: The mark was noted for the first passphrase alone, as only a seal that wrote a file noted the second, so the first one's backup took it off and the second signed after a restart with no backup.
/// Owner: app
#[test]
fn a_vault_closed_unwritten_keeps_its_mark_for_each_key_that_waited() {
    let view = TestView::device().with_selftest_passed();
    let one = Words::with(&[("one", Waits)]);
    let two = Words::with(&[("two", Waits)]);
    let one_done = Words::with(&[("one", Copied)]);
    let all_done = Words::with(&[("one", Copied), ("two", Copied)]);
    for lost in [false, true] {
        let (mut state, id) = open_again(&view, 0, &one, true);
        if lost {
            // The mark is off the open vault, and the seal that would have written it again is not
            // made: the file still says the key waits.
            opened(&mut state, id, &lent(&view, &one_done));
            assert!(!marked(&state, id));
        }
        before_seal(&mut state, id, &lent(&view, &two));
        assert!(marked(&state, id));
        let changed = state.open.each().iter().any(|o| o.changes > 0);
        assert_eq!(changed, lost, "a vault with nothing new is not written");

        state.pending_marks = over_a_lock(&state.pending_marks);
        opened(&mut state, id, &lent(&view, &one_done));
        assert!(
            marked(&state, id),
            "the second waits, not here; lost {lost}"
        );
        opened(&mut state, id, &lent(&view, &all_done));
        assert!(!marked(&state, id));
    }
}

/// Invariant: The mark a key is saved with while it waits comes off at the unlock of the file its vault was sealed into, once the key has its copy; one that was in the vault before, for a key not here, stays beside it.
/// Regression: Only a mark the lock made was this session's, so a key saved before its backup and backed up with the vault locked was held after every restart, as on main.
/// Owner: app
#[test]
fn the_mark_a_key_was_saved_with_comes_off_as_the_locks_does() {
    let view = TestView::device().with_selftest_passed();
    let one = Words::with(&[("one", Waits)]);
    let one_done = Words::with(&[("one", Copied)]);
    // Saved beside the words alone, whose mark an earlier session left, or into a vault without.
    for earlier in [false, true] {
        let mut state = start(&view);
        let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
        if earlier {
            put(&mut state, id, None, BACKUP_PENDING);
        }
        let cx = lent(&view, &one);
        let fp = one.keys.all().next().expect("the key").fingerprint;
        let record = crate::save::key_record(KeyId::minted(0), fp, true, &[], &cx);
        let staged = faraday_keys::vault::Staged::Held(record.expect("its record"));
        assert!(crate::update::put_staged(&mut state, Some(id), staged, false, &cx).is_ok());
        let (mut next, now) = locked_and_opened(&view, state, id, &one, true);
        // Of each marked record: whether it stores a passphrase.
        let marks = |state: &State| -> Vec<bool> {
            let records = state.open.store.records(now);
            let marked = records.of(kind::KEY);
            let marked = marked.filter(|(_, r)| crate::pending::pending(*r));
            marked.map(|(_, r)| r.has(field::KEY_PASSPHRASE)).collect()
        };
        let (left, saved): (&[bool], &[bool]) = if earlier {
            (&[false], &[false, true])
        } else {
            (&[], &[true])
        };
        assert_eq!(marks(&next), saved, "both are in the file, marked");
        opened(&mut next, now, &lent(&view, &one_done));
        assert_eq!(marks(&next), left, "the earlier session's stays");
    }
}
