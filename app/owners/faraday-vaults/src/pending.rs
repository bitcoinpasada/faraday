//! The mark "backup pending" on a vault's key records and the `held` lines of its plans (`main`'s
//! `held.rs`): made before a vault is sealed for each key the session holds, taken off once a copy
//! that covers the record's key is written, and at an unlock only where a lock of this session made
//! the mark in that very file. Only this module changes a mark that is there already; a record put
//! into a vault is marked as it is made (`key_record_flags`), and that mark is this session's too
//! ([`saved`]).

use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, Read as Session};
use faraday_kernel::vaults;
use faraday_kernel::{Carried, CarryName, CarryValue, Ctx, Effects, KeyId, Notice, Public, shared};
use faraday_keys::vault::{OpenVaults, RecordView, VaultId, key_record_id};
use faraday_text::{Text, text};
use faraday_vault::records::{BACKUP_PENDING, field, kind};

use crate::{Msg, Out, State};

/// The marks this session's locks made, across the next lock: public hashes only. An entry that
/// does not read leaves every mark in its file.
pub(crate) const MARKED: CarryName = CarryName::new("vaults.marked-files", false, false);

/// A key record a lock of this session marked, in the file its seal wrote.
#[derive(Public, CarryValue, PartialEq, Eq)]
struct Sealed {
    vault: [u8; 32],
    record: [u8; 32],
    /// The SHA-256 of the file.
    file: [u8; 32],
    /// The identities of the keys here it was marked for.
    keys: Vec<[u8; 32]>,
}

#[derive(Public, CarryValue)]
struct SealedMarks(Vec<Sealed>);

/// A mark made in an open vault whose seal has not written its file yet.
#[derive(Public)]
struct Waiting {
    open: VaultId,
    vault: [u8; 32],
    record: [u8; 32],
    keys: Vec<[u8; 32]>,
}

/// Which marks this session's locks made, and in which files.
#[derive(Public, Default)]
pub(crate) struct Marks {
    waiting: Vec<Waiting>,
    sealed: Vec<Sealed>,
}

impl Marks {
    pub(crate) fn start(carried: &mut Carried) -> Marks {
        Marks {
            waiting: Vec::new(),
            sealed: carried
                .take::<SealedMarks>(MARKED)
                .map(|m| m.0)
                .unwrap_or_default(),
        }
    }

    pub(crate) fn carry(&self, into: &mut Carried) {
        if !self.sealed.is_empty() {
            into.put(MARKED, &SealedMarks(self.sealed.clone()));
        }
    }

    /// Record `record` of open vault `open`, opened from the file `from`, is marked for `keys`:
    /// afresh when `fresh`, else added to a mark this session made in that file or for this seal.
    /// A mark from an earlier session stays unknown here. A mark this session made in that file
    /// is for `keys` too from now on, whatever this seal does: one that writes nothing leaves
    /// that file as the vault, and its mark must not come off while one of them waits (the
    /// condition `main` states above its `note_sealed_for`, as keys here go one at a time).
    fn note(
        &mut self,
        (open, vault, from): (VaultId, [u8; 32], Option<[u8; 32]>),
        record: [u8; 32],
        keys: &[[u8; 32]],
        fresh: bool,
    ) {
        let its = |s: &&mut Sealed| s.vault == vault && s.record == record && Some(s.file) == from;
        for mark in self.sealed.iter_mut().filter(its) {
            add(&mut mark.keys, keys);
        }
        let waiting = self
            .waiting
            .iter()
            .position(|w| w.open == open && w.record == record)
            .map(|at| self.waiting.remove(at).keys);
        let mut all = match (waiting, fresh) {
            (_, true) => Vec::new(),
            (Some(keys), false) => keys,
            (None, false) => match from.and_then(|f| self.keys_of(vault, record, f)) {
                Some(keys) => keys.to_vec(),
                None => return,
            },
        };
        add(&mut all, keys);
        self.waiting.push(Waiting {
            open,
            vault,
            record,
            keys: all,
        });
    }

    /// Open vault `open` was sealed into the file whose SHA-256 is `file`: the marks made in it are
    /// that file's. A seal that writes nothing ties none ([`Marks::note`] has added its keys to
    /// the file the vault stays in).
    pub(crate) fn sealed(&mut self, open: Option<VaultId>, file: [u8; 32]) {
        let (its, rest): (Vec<Waiting>, Vec<Waiting>) = core::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|w| Some(w.open) == open);
        self.waiting = rest;
        for w in its {
            self.sealed.push(Sealed {
                vault: w.vault,
                record: w.record,
                file,
                keys: w.keys,
            });
        }
    }

    /// The keys a lock of this session marked the record for in the file `file`.
    fn keys_of(&self, vault: [u8; 32], record: [u8; 32], file: [u8; 32]) -> Option<&[[u8; 32]]> {
        self.sealed
            .iter()
            .rev()
            .find(|s| s.vault == vault && s.record == record && s.file == file)
            .map(|s| s.keys.as_slice())
    }
}

/// Adds each of `more` that `keys` does not have.
fn add(keys: &mut Vec<[u8; 32]>, more: &[[u8; 32]]) {
    for key in more {
        if !keys.contains(key) {
            keys.push(*key);
        }
    }
}

/// A key record of a held key's words: its place, its flags, its id and the identities of the held
/// keys of its words.
type Row = (usize, u8, Option<[u8; 32]>, Vec<[u8; 32]>);

/// The first byte of a key record's flags, 0 where it has none.
fn flags(r: RecordView<'_>) -> u8 {
    r.public(field::KEY_FLAGS)
        .and_then(|f| f.first().copied())
        .unwrap_or(0)
}

pub(crate) fn pending(r: RecordView<'_>) -> bool {
    flags(r) & BACKUP_PENDING != 0
}

/// Whether what vault `id` keeps can be changed and sealed again.
fn writable(store: &OpenVaults, id: VaultId) -> bool {
    store.read_only(id).is_none() && !store.is_locked(id)
}

/// The places of the session's keys that have the words of `r`.
fn of_its_words(
    c: &Compute,
    store: &OpenVaults,
    session: &dyn Session,
    r: RecordView<'_>,
) -> Vec<usize> {
    let keys = session.keys();
    (0..keys.len())
        .filter(|&k| store.same_words(c, keys, r, k))
        .collect()
}

/// The identities of the session's keys that wait for their backup, those whose hold a backup flow
/// keeps left out.
fn waiting_here(session: &dyn Session) -> Vec<faraday_keys::KeyId> {
    session
        .key_ids()
        .into_iter()
        .filter(|k| session.hold_is_stored(*k))
        .filter_map(|k| identity(session, k))
        .collect()
}

/// Costs a comparison of two hashes for each of `held` and each key record of open vault `id`, and
/// a parse of the words of either the first time. The key records of the words of `held`.
fn rows(store: &OpenVaults, id: VaultId, held: &[faraday_keys::KeyId], cx: &Ctx<'_>) -> Vec<Row> {
    let session = cx.view.session;
    store
        .records(id)
        .of(kind::KEY)
        .filter_map(|(at, r)| {
            let its: Vec<[u8; 32]> = of_its_words(cx.compute, store, session, r)
                .into_iter()
                .filter_map(|k| Some(session.keys().info(k)?.id))
                .filter(|k| held.contains(k))
                .map(|k| k.0)
                .collect();
            (!its.is_empty()).then(|| (at, flags(r), key_record_id(r), its))
        })
        .collect()
}

/// The ids of the key records of open vault `id` that say their backup is pending.
pub(crate) fn marked_in(store: &OpenVaults, id: VaultId) -> Vec<[u8; 32]> {
    let records = store.records(id);
    let marked = records.of(kind::KEY).filter(|(_, r)| pending(*r));
    marked.filter_map(|(_, r)| key_record_id(r)).collect()
}

/// Costs what [`before_seal`] costs. A record of this session was put into open vault `id`, which
/// said `before` of its key records that their backup is pending ([`marked_in`]): one that says so
/// and was not among them was marked now, for the keys here of its words that wait. Its mark comes
/// off at an unlock as one the lock makes does; `main` took it for an earlier session's, so a key
/// saved before its backup, and backed up with the vault locked, was held for good.
pub(crate) fn saved(state: &mut State, id: VaultId, before: &[[u8; 32]], cx: &Ctx<'_>) {
    let store = &state.open.store;
    let Some(vault) = store.vault_id(id) else {
        return;
    };
    if marked_in(store, id).iter().all(|r| before.contains(r)) {
        return;
    }
    let from = store.opened_digest(id);
    for (_, was, record, its) in rows(store, id, &waiting_here(cx.view.session), cx) {
        if let Some(record) = record
            && was & BACKUP_PENDING != 0
            && !before.contains(&record)
        {
            let at = (id, vault, from);
            state.pending_marks.note(at, record, &its, true);
        }
    }
}

/// Costs a comparison of two hashes for each held key and each key record, and a parse of the words
/// of either the first time. Before open vault `id` is sealed: every key record of a held key's
/// words says so, whichever passphrase it stores, as a pending record holds every key of its words
/// (`main`'s `held_sweep`). A key whose hold a backup flow keeps is not among them. A vault marked
/// anew is changed.
pub(crate) fn before_seal(state: &mut State, id: VaultId, cx: &Ctx<'_>) {
    let held = waiting_here(cx.view.session);
    let store = &mut state.open.store;
    let Some(vault) = store.vault_id(id) else {
        return;
    };
    if held.is_empty() || !writable(store, id) {
        return;
    }
    let from = store.opened_digest(id);
    let mut changed = false;
    for (at, was, record, its) in rows(store, id, &held, cx) {
        let fresh = was & BACKUP_PENDING == 0;
        if let Some(record) = record {
            state
                .pending_marks
                .note((id, vault, from), record, &its, fresh);
        }
        if fresh {
            changed |= store.set_public(id, at, field::KEY_FLAGS, &[was | BACKUP_PENDING]);
        }
    }
    if changed {
        state.open.edited(id);
    }
}

/// The identity of session key `id`.
fn identity(session: &dyn Session, id: KeyId) -> Option<faraday_keys::KeyId> {
    let fp = session.key(id)?.fingerprint;
    session.keys().find(fp).map(|info| info.id)
}

/// Whether a copy of session key `k` takes the mark off record `r` of its words: one with no
/// passphrase at once; one that stores a passphrase when `k` is that one's key, or a copy of that
/// key is written too (`main`'s `copy_clears`).
fn covers(store: &OpenVaults, session: &dyn Session, r: RecordView<'_>, k: usize) -> bool {
    let keys = session.keys();
    !r.has(field::KEY_PASSPHRASE)
        || store.stores_passphrase_of(r, keys, k)
        || keys.all().enumerate().any(|(j, key)| {
            session.hold_of(key.id).copied && store.stores_passphrase_of(r, keys, j)
        })
}

/// The session's word that a key's copy is written, or that a backup flow keeps its hold, takes the
/// key's marks off the open vaults ([`clear_for`]). Each vault so edited is told: the session
/// holds the other keys of a marked record's words too, and would have the next seal mark them
/// again.
pub(crate) fn follow(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let mut fx = Effects::none();
    if let Notice::Shared(shared::Changed::Session(
        session::Changed::HeldReleased(key) | session::Changed::HeldByFlow(key),
    )) = notice
    {
        for vault in clear_for(state, *key, cx) {
            let edited = vaults::Changed::Edited(vault);
            fx = fx.out(Out::Shared(shared::Changed::Vaults(edited)));
        }
    }
    fx
}

/// Costs what [`before_seal`] costs, for each open vault. A copy of session key `id` is written, or
/// a backup flow keeps its hold from now: the mark comes off each record in the open vaults that
/// copy covers, unless another passphrase of the words was made here and waits still, and the key's
/// `held` line leaves every plan (`main`'s `held_clear_marks`). The vaults changed.
pub(crate) fn clear_for(state: &mut State, id: KeyId, cx: &Ctx<'_>) -> Vec<VaultId> {
    let (c, session) = (cx.compute, cx.view.session);
    let keys = session.keys();
    let Some(fp) = session.key(id).map(|k| k.fingerprint) else {
        return Vec::new();
    };
    let Some(k) = keys.position(fp) else {
        return Vec::new();
    };
    let other_made = keys.with_same_words(c, k).into_iter().any(|o| {
        o != k
            && keys
                .info(o)
                .is_some_and(|i| i.has_passphrase && session.hold_of(i.id).made_here)
    });
    let named = text!("{}", fp);
    let open: Vec<VaultId> = state.open.store.ids().collect();
    let mut edited = Vec::new();
    for vault in open {
        let store = &mut state.open.store;
        if !writable(store, vault) {
            continue;
        }
        let marks: Vec<(usize, u8)> = if other_made {
            Vec::new()
        } else {
            store
                .records(vault)
                .of(kind::KEY)
                .filter(|(_, r)| pending(*r) && store.same_words(c, keys, *r, k))
                .filter(|(_, r)| covers(store, session, *r, k))
                .map(|(at, r)| (at, flags(r)))
                .collect()
        };
        let plans: Vec<(usize, Text)> = store
            .records(vault)
            .of(kind::PLAN)
            .filter_map(|(at, r)| {
                Some((
                    at,
                    without_held(r.public_text(field::PLAN_ANSWERS)?, &named)?,
                ))
            })
            .collect();
        let mut changed = false;
        for (at, was) in marks {
            changed |= store.set_public(vault, at, field::KEY_FLAGS, &[was & !BACKUP_PENDING]);
        }
        for (at, text) in plans {
            changed |= store.set_public(vault, at, field::PLAN_ANSWERS, text.as_bytes());
        }
        if changed {
            state.open.edited(vault);
            edited.push(vault);
        }
    }
    edited
}

/// The plan's text without the `held` line of the key `named`; `None` where it has none.
fn without_held(text: &str, named: &Text) -> Option<Text> {
    let is = |l: &str| {
        l.strip_prefix("held ")
            .is_some_and(|h| h.trim().eq_ignore_ascii_case(named))
    };
    if !text.lines().any(is) {
        return None;
    }
    let mut kept = Text::new();
    for line in text.lines().filter(|l| !is(l)) {
        kept.push_str(line);
        kept.push_str("\n");
    }
    Some(kept)
}

/// Costs what [`before_seal`] costs. Vault `id` was opened: the mark comes off each key record a
/// lock of this session marked in that very file, once every key it was marked for and every key
/// here of its words has a copy written since the app started, with none held. A vault locked while
/// that copy was written keeps no hold for the next start; a mark from an earlier session, in
/// another copy of the vault too, stays, as it may be kept for a key that is not here (`main`'s
/// `held_unlock_clear`).
pub(crate) fn opened(state: &mut State, id: VaultId, cx: &Ctx<'_>) {
    let session = cx.view.session;
    let store = &mut state.open.store;
    let (Some(vault), Some(file)) = (store.vault_id(id), store.opened_digest(id)) else {
        return;
    };
    if !writable(store, id) {
        return;
    }
    let done = |key: faraday_keys::KeyId| session.hold_of(key).copied;
    let marks: Vec<(usize, u8)> = store
        .records(id)
        .of(kind::KEY)
        .filter(|(_, r)| pending(*r))
        .filter(|(_, r)| {
            let marked = key_record_id(*r)
                .and_then(|record| state.pending_marks.keys_of(vault, record, file));
            if !marked.is_some_and(|keys| keys.iter().all(|k| done(faraday_keys::KeyId(*k)))) {
                return false;
            }
            let its = of_its_words(cx.compute, store, session, *r);
            let all_done = its
                .iter()
                .all(|&k| session.keys().info(k).is_some_and(|i| done(i.id)));
            all_done && its.iter().any(|&k| covers(store, session, *r, k))
        })
        .map(|(at, r)| (at, flags(r)))
        .collect();
    let mut changed = false;
    for (at, was) in marks {
        changed |= store.set_public(id, at, field::KEY_FLAGS, &[was & !BACKUP_PENDING]);
    }
    if changed {
        state.open.edited(id);
    }
}
