//! A lock's seals, one open vault at a time (`main`'s `vault/seal.rs`): the front half draws the
//! randomness and makes the job, which marks the vault sealing in the store; the back half puts
//! the file in the Outbox, closes the vault and goes on to the next. Each step takes the store
//! (the vault composite's, `&mut`) and says what comes next as a [`Next`]; `update.rs` turns it
//! into effects.

use std::collections::VecDeque;

use faraday_crypto::work::Compute;
use faraday_crypto::{Zeroizing, sha256};
use faraday_kernel::session::NoRandomness;
use faraday_kernel::vaults::{copy_need_mib, read_vault, seal_need_mib, vault_holds};
use faraday_kernel::{ChangeId, Ctx};
use faraday_keys::vault::{OpenVaults, Room, SEAL_RANDOM_LEN, VaultId};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::file::{CEILING, Error};

use crate::msg::Done;
use crate::outcome::{How, Kept, Outcome, Why};
use crate::state::{Run, State, Target};
use crate::words::Stopped;

/// The bytes one draw asks for: the seal's randomness, and 32 more the new entries' UUIDs come
/// from when the vault has any (`main` drew them in two answers, the second only for new
/// entries; one answer serves both and is never stored).
pub(crate) fn draw_len(uuids: usize) -> usize {
    SEAL_RANDOM_LEN + if uuids > 0 { 32 } else { 0 }
}

/// What the run does next.
pub(crate) enum Next {
    /// Nothing is waiting on this event.
    Nothing,
    /// Read what this computer has free, then draw this many random bytes ([`free`]).
    Draw(usize),
    /// Ask the session for this many random bytes.
    Take(usize),
    /// Seal on the worker.
    Job(Box<SealWork>),
    /// Put the sealed file in the Outbox, over the copy it was opened from (`copies`, that
    /// file's SHA-256) and over nothing else.
    Put {
        name: Text,
        bytes: Bytes,
        copies: Vec<[u8; 32]>,
    },
    /// The queue is empty: answer the runtime's `Close`.
    Finish(ChangeId),
    /// A vault could not be sealed in a lock that does not let it go: it stays open with its
    /// changes, the rest stay open untouched, and the runtime's `Close` is answered as stopped
    /// with a note naming the vault (05 §7.2 step 3).
    Stop(ChangeId, Stopped),
}

/// A vault's seal to run on the worker: its job, which wipes as it ends.
pub struct SealWork {
    pub(crate) job: faraday_keys::job::SealJob,
    pub(crate) id: VaultId,
    pub(crate) name: Text,
}

/// Why a sealing Lock cannot seal an open vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cannot {
    /// Its contents are past the most a vault holds, by this many bytes.
    Over(usize),
    /// A record in it cannot be written as it is.
    Unwritable,
}

/// Costs a walk of the records and, only where the vault does not fit, a document write. Whether
/// the seal of open vault `id` would be refused for its size, decided on the exact count only: a
/// vault the computer lacks the memory to count is not past anything, and goes on to the seal's
/// own check (`main`'s `cannot_seal`).
pub fn cannot_seal(store: &OpenVaults, c: &Compute, id: VaultId) -> Option<Cannot> {
    let none: &[&Record] = &[];
    match store.fit(c, id, &[], none) {
        Room::Fits | Room::Short(_) => None,
        Room::Full => match store.records(id).counted(c) {
            Some(usize::MAX) => Some(Cannot::Unwritable),
            Some(n) => {
                let slot = store.limit_of(id).unwrap_or(CEILING);
                (n > slot).then_some(Cannot::Over(n - slot))
            }
            None => None,
        },
    }
}

/// Costs a walk of the records changed and no more where the bound's figure fits what is free or
/// Argon2id's memory alone is over it; else a copy of the document and a count of it. The memory
/// a seal of open vault `id` at Argon2id's `memory` KiB needs, MiB, where `free` MiB is less
/// (`main`'s `seal_refusal`, F206 point 4). The bound only says "certainly fits": where the exact count
/// cannot be made for want of memory, the bound's figure stands and the seal is refused.
fn short_for(store: &OpenVaults, c: &Compute, id: VaultId, memory: u32, free: u32) -> Option<u32> {
    let held = store.held(id)?;
    let mut need = seal_need_mib(memory, held);
    // No count of the document changes an answer Argon2id's memory alone gives.
    if need > free
        && seal_need_mib(memory, (0, 0)) <= free
        && copy_need_mib(held.0) <= free
        && let Some(exact) = store.held_exact(c, id)
    {
        need = seal_need_mib(memory, exact);
    }
    (need > free).then_some(need)
}

/// Costs what [`cannot_seal`] and [`short_for`] cost, that twice for a new memory step. What is
/// free as the seal of the vault being met starts, each vault of a lock read for itself (the
/// caller tells the store): short of what the seal takes, nothing is drawn or made and the vault
/// stays open with its changes, in an idle lock too. An idle lock gives up a new memory step, and
/// only where a seal at the file's own step fits what was just read: the vault is then sealed so,
/// on this same reading, and the Locked sheet says it (`docs/VAULT.md` §8). A computer that does
/// not say what it has free seals: that is no ground to keep a vault from being saved.
pub(crate) fn free(
    state: &mut State,
    store: &mut OpenVaults,
    n: usize,
    free: Option<u32>,
    cx: &Ctx<'_>,
) -> Next {
    let Some(run) = state.run.as_mut() else {
        return Next::Nothing;
    };
    let Some(id) = run.running.as_ref().map(|t| t.id) else {
        return Next::Nothing;
    };
    // Its lines and the vaults sealed before it may have changed what it holds since the lock
    // began, and what is free may allow a count that could not be made then.
    let cannot = match cannot_seal(store, cx.compute, id) {
        Some(cannot) if run.close.is_some() => Some(why_not(cannot)),
        _ => None,
    };
    if let Some(why) = cannot {
        let Some(target) = run.running.take() else {
            return Next::Nothing;
        };
        return match fail(state, target, why) {
            Some(next) => next,
            None => advance(state, store, cx),
        };
    }
    let short = |memory: Option<faraday_vault::Cost>| {
        short_for(store, cx.compute, id, memory?.memory_kib, free?)
    };
    // A step the seal could not allocate does not fit, whatever is read as free.
    let step = run.step_failed.contains(&id);
    let need = match short(store.next_cost(id)) {
        None if !step => return Next::Take(n),
        need => need,
    };
    let idle = run.idle && run.close.is_some();
    let own = short(store.own_cost(id));
    if idle && store.has_step(id) && own.is_none() {
        if let Some(cost) = store.next_cost(id) {
            run.step_dropped.push((id, cost.memory_kib));
        }
        store.clear_step(id);
        return Next::Take(n);
    }
    let need = need.or(own).unwrap_or_default();
    let Some(target) = run.running.take() else {
        return Next::Nothing;
    };
    match fail(state, target, Why::Memory(need)) {
        Some(next) => next,
        None => advance(state, store, cx),
    }
}

/// Why a vault that [`cannot_seal`] is not sealed, as the lock says it.
fn why_not(cannot: Cannot) -> Why {
    match cannot {
        Cannot::Over(n) => Why::Full(n),
        Cannot::Unwritable => Why::CannotWrite,
    }
}

/// A lock of every open vault, `close` the runtime's change to answer when the last is met. A
/// run already under way (a vault sealing for its passphrase change, or the card's Lock) goes on
/// to its end first; the rest of the vaults then follow it and the change is answered at the end
/// (05 §7.2 step 2). A sealing lock the person asked for stops before it seals anything where a
/// vault's changes are past the ceiling (`main`'s `lock_would_lose`).
pub(crate) fn begin_lock(
    state: &mut State,
    store: &mut OpenVaults,
    targets: Vec<Target>,
    seal: bool,
    idle: bool,
    close: ChangeId,
    cx: &Ctx<'_>,
) -> Next {
    state.outcomes.clear();
    state.closed = false;
    match state.run.as_mut() {
        Some(run) => {
            run.close = Some(close);
            run.seal = seal;
            run.idle = idle;
            for t in targets {
                // One met already is not met twice, but what this lock may let go it may let go.
                match run
                    .running
                    .iter_mut()
                    .chain(run.queue.iter_mut())
                    .find(|k| k.id == t.id)
                {
                    Some(known) => known.named = t.named,
                    None => run.queue.push_back(t),
                }
            }
            Next::Nothing
        }
        None => {
            if !idle {
                for t in &targets {
                    if t.named
                        || t.edits == 0
                        || store.vault_id(t.id).is_none()
                        || store.read_only(t.id).is_some()
                    {
                        continue;
                    }
                    if let Some(cannot) = cannot_seal(store, cx.compute, t.id) {
                        return stop(state, close, t.id, t.name.clone(), why_not(cannot));
                    }
                }
            }
            state.run = Some(Run {
                queue: VecDeque::from(targets),
                running: None,
                close: Some(close),
                seal,
                idle,
                step_failed: Vec::new(),
                step_dropped: Vec::new(),
                lost: Vec::new(),
                kept: None,
            });
            advance(state, store, cx)
        }
    }
}

/// Locks one open vault alone (the vault card's Lock): sealed into the Outbox when changed and
/// closed; the rest stay open. Refused (`false`) while a run is under way, as `main`'s
/// `vault_lock_one` is. A vault that cannot be sealed stays open with its changes.
pub(crate) fn begin_one(
    state: &mut State,
    store: &mut OpenVaults,
    target: Target,
    cx: &Ctx<'_>,
) -> Option<Next> {
    if state.run.is_some() {
        return None;
    }
    state.outcomes.clear();
    state.run = Some(Run {
        queue: VecDeque::from([target]),
        running: None,
        close: None,
        seal: true,
        idle: false,
        step_failed: Vec::new(),
        step_dropped: Vec::new(),
        lost: Vec::new(),
        kept: None,
    });
    Some(advance(state, store, cx))
}

/// The run ends with the seal running given up, and the lock goes on: the vault being sealed and
/// those not met that are changed are let go with their changes lost, the rest are closed.
pub(crate) fn give_up(state: &mut State, close: ChangeId) -> Next {
    if let Some(run) = state.run.take() {
        let met = run.running.into_iter().map(|t| (t, true));
        let rest = run.queue.into_iter().map(|t| {
            let changed = t.edits > 0;
            (t, changed)
        });
        for (target, lost) in met.chain(rest) {
            state.outcomes.push(Outcome {
                id: Some(target.id),
                name: target.name,
                how: if lost {
                    How::Lost(Why::Failed)
                } else {
                    How::Closed
                },
                kept: None,
            });
        }
    }
    state.pending = None;
    state.closed = true;
    Next::Finish(close)
}

/// The run ends here: the vault named stays open with its changes, the rest are not met, and
/// the lock is stopped.
fn stop(state: &mut State, close: ChangeId, id: VaultId, name: Text, why: Why) -> Next {
    // A person's lock that ran short of memory is remembered with the vault, so that the Lock
    // sheet names it and offers Lock without saving.
    if let Why::Memory(mib) = why
        && !state.run.as_ref().is_some_and(|r| r.idle)
    {
        state.short = Some((id, mib));
    }
    state.run = None;
    state.outcomes.push(Outcome {
        id: Some(id),
        name: name.clone(),
        how: How::Kept(why),
        kept: None,
    });
    Next::Stop(close, Stopped { name, why })
}

/// The next vault of the queue, until one needs the session or the worker. In a lock of every
/// vault only a sealed vault is closed as the run goes: one that is let go, unchanged or
/// read-only stays open until the wipe, so that a lock that stops later leaves it as it was
/// (`main`'s `seal_close`).
pub(crate) fn advance(state: &mut State, store: &mut OpenVaults, cx: &Ctx<'_>) -> Next {
    loop {
        let Some(run) = state.run.as_mut() else {
            return Next::Nothing;
        };
        if run.running.is_some() {
            return Next::Nothing;
        }
        let Some(mut target) = run.queue.pop_front() else {
            let close = run.close;
            state.run = None;
            return match close {
                Some(id) => {
                    state.closed = true;
                    Next::Finish(id)
                }
                None => Next::Nothing,
            };
        };
        let all = run.close.is_some();
        let id = target.id;
        // A vault already gone from the store has nothing to seal.
        if store.vault_id(id).is_none() {
            continue;
        }
        // An item moved out of this vault waits in a vault the lock let go unsealed: this one is
        // let go with it, its last sealed file still holding the item.
        if all && target.waits_for.iter().any(|t| run.lost.contains(t)) {
            run.lost.push(id);
            state.outcomes.push(Outcome {
                id: Some(target.id),
                name: target.name,
                how: How::Lost(Why::Declined),
                kept: None,
            });
            continue;
        }
        // Its plans take the counts of the vaults sealed before it (`main`'s `seals_write`): a line
        // that changed is a change, and the vault is sealed with it.
        if crate::seals::write(store, cx.compute, id, &state.seen) {
            target.edits += 1;
            state.lined.push(id);
        }
        // A read-only vault, or one nobody changed, is closed as it is: a file's bytes change
        // only when there is something to keep.
        let changed = target.edits != 0 || store.rekeyed(id);
        if store.read_only(id).is_some() || !changed {
            if !all {
                store.close(id);
            }
            state.outcomes.push(Outcome {
                id: Some(target.id),
                name: target.name,
                how: How::Closed,
                kept: None,
            });
            continue;
        }
        // Nothing is drawn from a seed that has not arrived: a missing seed refuses, it does not
        // produce zeros (`main`'s fix a3c29e5c9).
        if !cx.view.session.seeded() {
            if let Some(next) = fail(state, target, Why::NoSeed) {
                return next;
            }
            continue;
        }
        let Some(uuids) = store.uuid_bytes(id) else {
            if let Some(next) = fail(state, target, Why::CannotWrite) {
                return next;
            }
            continue;
        };
        run.running = Some(target);
        return Next::Draw(draw_len(uuids));
    }
}

/// A vault that could not be sealed, and the reason kept. In a lock of one vault it stays open
/// with its changes and the run ends. In a lock of every vault the person asked for, the run
/// ends and the lock stops with it open (the owner's call of 2026-11-30: `main` stopped there).
/// An idle lock has no one to ask: the vault is let go and the lock goes on, but one whose seal
/// ran out of memory stops too (`main`'s `sealed`). `None`: the run goes on.
pub(crate) fn fail(state: &mut State, target: Target, why: Why) -> Option<Next> {
    let (close, idle) = state
        .run
        .as_ref()
        .map_or((None, false), |r| (r.close, r.idle));
    // A Lock without saving lets go a vault the sheet named, or any while the seals wait for
    // randomness, only where its seal cannot be made (`main`'s `may_lose`); every other seals.
    let may_lose = target.named && state.run.as_ref().is_some_and(|r| !r.seal);
    if let Some(run) = state.run.as_mut()
        && close.is_some()
        && (may_lose || (idle && !matches!(why, Why::Memory(_))))
    {
        run.lost.push(target.id);
    }
    match close {
        Some(_) if may_lose => {
            state.outcomes.push(Outcome {
                id: Some(target.id),
                name: target.name,
                how: How::Lost(why),
                kept: None,
            });
            None
        }
        None => {
            state.run = None;
            state.outcomes.push(Outcome {
                id: Some(target.id),
                name: target.name,
                how: How::Kept(why),
                kept: None,
            });
            Some(Next::Nothing)
        }
        Some(close) if !idle || matches!(why, Why::Memory(_)) => {
            Some(stop(state, close, target.id, target.name, why))
        }
        Some(_) => {
            state.outcomes.push(Outcome {
                id: Some(target.id),
                name: target.name,
                how: How::Lost(why),
                kept: None,
            });
            None
        }
    }
}

/// Costs what `read_vault` costs. The session's answer to the draw: the job made at once, the
/// randomness copied into the job and wiped here, none kept in the state.
pub(crate) fn drawn(
    state: &mut State,
    store: &mut OpenVaults,
    answer: Result<Bytes, NoRandomness>,
    cx: &Ctx<'_>,
) -> Next {
    let Some(target) = state.run.as_mut().and_then(|r| r.running.take()) else {
        return Next::Nothing;
    };
    let mut kept = None;
    let made = answer.ok().and_then(|bytes| {
        let bytes = bytes.expose();
        let n = store.uuid_bytes(target.id)?;
        let len = draw_len(n);
        if bytes.len() < len {
            return None;
        }
        let mut random = Zeroizing::new([0u8; SEAL_RANDOM_LEN]);
        random.copy_from_slice(&bytes[..SEAL_RANDOM_LEN]);
        let uuids = if n == 0 {
            Zeroizing::new(Vec::new())
        } else {
            uuid_bytes_from(&bytes[SEAL_RANDOM_LEN..len], n)
        };
        let now = cx.view.clock.checked();
        kept = read_kept(store, target.id, cx);
        store.seal_job(target.id, &random, &uuids, now)
    });
    match made {
        Some(job) => {
            if let Some(run) = state.run.as_mut() {
                run.running = Some(target.clone());
                run.kept = kept;
            }
            Next::Job(Box::new(SealWork {
                job,
                id: target.id,
                name: target.name,
            }))
        }
        None => {
            // The answer was none or short, or the store gave no job: no seed is the cause
            // unless the store refused (it did not mark the vault).
            let why = if store.uuid_bytes(target.id).is_none() {
                Why::CannotWrite
            } else {
                Why::NoSeed
            };
            match fail(state, target, why) {
                Some(next) => next,
                None => advance(state, store, cx),
            }
        }
    }
}

/// Costs what `read_vault` costs. What open vault `id` holds, as it goes into its seal.
fn read_kept(store: &OpenVaults, id: VaultId, cx: &Ctx<'_>) -> Option<Kept> {
    let keys = cx.view.session.keys();
    let read = read_vault(store, cx.compute, keys, id, &|t| {
        faraday_intake::wallet::described(cx.compute, t)
    });
    Some(Kept {
        vault: store.vault_id(id)?,
        holds: vault_holds(&read),
    })
}

/// The worker's answer.
pub(crate) fn sealed(state: &mut State, store: &mut OpenVaults, done: Done, cx: &Ctx<'_>) -> Next {
    let Done { sealed, id, name } = done;
    let held = state
        .run
        .as_ref()
        .and_then(|r| r.running.as_ref())
        .is_some_and(|r| r.id == id);
    if !held {
        // The run is gone: the vault is let go as it is, its changes kept, so that it can be
        // edited and sealed again (`main`'s `sealed` with no run).
        store.seal_ended(id, false);
        return Next::Nothing;
    }
    let (edits, named, waits_for) = state
        .run
        .as_ref()
        .and_then(|r| r.running.as_ref())
        .map_or((0, false, Vec::new()), |r| {
            (r.edits, r.named, r.waits_for.clone())
        });
    match sealed.into_file() {
        Ok(bytes) => {
            // The count the file carries and its digest, read before the vault closes.
            let count = store.seal_state(id).map_or(1, |(_, s)| s.count + 1);
            state.pending = Some((count, sha256(&bytes)));
            // Only the file this vault was opened from is replaced: never a file of another
            // vault, an export, or a newer copy of this one (VAULT §5).
            let copies = store.opened_digest(id).into_iter().collect();
            if let Some(run) = state.run.as_mut() {
                run.running = Some(Target {
                    id,
                    name: name.clone(),
                    edits,
                    named,
                    waits_for,
                });
            }
            Next::Put {
                name,
                bytes: Bytes::new(bytes),
                copies,
            }
        }
        Err(e) => job_failed(
            state,
            store,
            Target {
                id,
                name,
                edits,
                named,
                waits_for,
            },
            e,
            cx,
        ),
    }
}

/// A seal that gave no file, `e` why: the vault is let go from its sealing mark with its changes.
/// An idle lock that could not allocate the vault's new memory step meets it again for the file's
/// own ([`free`]), the step still waiting until that is known to fit (`main`'s `sealed`). Any
/// other failure is [`fail`]'s, a step dropped for this seal put back first.
pub(crate) fn job_failed(
    state: &mut State,
    store: &mut OpenVaults,
    target: Target,
    e: Error,
    cx: &Ctx<'_>,
) -> Next {
    let id = target.id;
    store.seal_ended(id, false);
    if let Some(run) = state.run.as_mut() {
        run.running = None;
    }
    let idle = state
        .run
        .as_ref()
        .is_some_and(|r| r.close.is_some() && r.idle);
    if idle && matches!(e, Error::Memory(_)) && store.has_step(id) {
        if let Some(run) = state.run.as_mut() {
            run.step_failed.push(id);
            run.queue.push_front(target);
        }
        return advance(state, store, cx);
    }
    if let Some(run) = state.run.as_mut()
        && let Some(at) = run.step_dropped.iter().position(|(v, _)| *v == id)
    {
        store.set_step(id, run.step_dropped.remove(at).1);
    }
    match fail(state, target, why_of(&e)) {
        Some(next) => next,
        None => advance(state, store, cx),
    }
}

/// The Outbox's answer: the vault is closed once its file is held, else it stays marked as
/// sealed-not and open (a lock of every vault the person asked for stops with it).
pub(crate) fn put(
    state: &mut State,
    store: &mut OpenVaults,
    taken: Option<Text>,
    cx: &Ctx<'_>,
) -> Next {
    let Some(mut target) = state.run.as_mut().and_then(|r| r.running.take()) else {
        return Next::Nothing;
    };
    let pending = state.pending.take();
    if let Some(name) = taken {
        // The name the file has in the Outbox: its own, or one beside a file it may not replace.
        target.name = name;
        let step_dropped = state
            .run
            .as_ref()
            .is_some_and(|r| r.step_dropped.iter().any(|(v, _)| *v == target.id));
        let vault = store.vault_id(target.id);
        store.seal_ended(target.id, true);
        let kept = state.run.as_mut().and_then(|r| r.kept.take());
        let (count, digest) = pending.unwrap_or((1, [0; 32]));
        // The vaults sealed after it record this count.
        if let Some(s) = state.seen.iter_mut().find(|s| Some(s.id) == vault)
            && count >= s.count
        {
            (s.count, s.digest) = (count, digest);
        }
        state.outcomes.push(Outcome {
            id: Some(target.id),
            name: target.name,
            how: How::Sealed {
                count,
                digest,
                step_dropped,
            },
            kept,
        });
    } else {
        store.seal_ended(target.id, false);
        if let Some(next) = fail(state, target, Why::Failed) {
            return next;
        }
    }
    advance(state, store, cx)
}

/// What a seal's error says as a fact: the memory and the ceiling name their figures.
fn why_of(e: &Error) -> Why {
    match e {
        Error::Full { over } => Why::Full(*over),
        Error::Memory(mib) => Why::Memory(*mib),
        Error::ReadOnly | Error::Unwritable(_) => Why::CannotWrite,
        _ => Why::Failed,
    }
}

/// `n` bytes for the UUIDs of new entries and groups, from one fresh answer: SHA-256 over a
/// domain string, the answer and a counter, block by block (`main`'s `uuid_bytes_from`). The
/// UUIDs need to differ, not to be secret, so one answer serves any number of them.
pub(crate) fn uuid_bytes_from(answer: &[u8], n: usize) -> Zeroizing<Vec<u8>> {
    let mut out = Zeroizing::new(Vec::with_capacity(n + 32));
    let mut input = Zeroizing::new(Vec::with_capacity(24 + answer.len() + 4));
    input.extend_from_slice(b"faraday vault seal uuids");
    input.extend_from_slice(answer);
    input.extend_from_slice(&0u32.to_be_bytes());
    let mut counter = 0u32;
    while out.len() < n {
        let tail = input.len() - 4;
        input[tail..].copy_from_slice(&counter.to_be_bytes());
        let block = Zeroizing::new(sha256(&input));
        out.extend_from_slice(&*block);
        counter += 1;
    }
    out.truncate(n);
    out
}
