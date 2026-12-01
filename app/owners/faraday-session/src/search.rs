//! `Search`: a vanity search over a loaded key (03 §7.3). `main`'s vanity grind
//! (`faraday-core` `vanity/mod.rs` `tick`), which tested a budget of candidates a tick, run here as
//! one stoppable job per slice, a round of candidates (about 100 ms), that answers the counter it
//! reached; the owner starts the next slice from that answer until a find, the end of the counters
//! or a stop, so no other light-lane job waits behind a search (05 §5.1).
//!
//! The owner builds the job (A35). The account dial reads the key's master behind the same `Arc`
//! (`Keys::job_view`, no words); the passphrase dial reads a copy of the key's words for the job's
//! time (`Keys::compare_view`, wiped as the job ends). The owner keeps the id of the search out
//! and the flag that stops its job, never a value: the find (its suffix a `SecretText`) goes to the
//! asker in the answer. A stop, a newer search, a moving session, the searched key removed and a
//! lock answer the search `Stopped` at once and its slice's late result is dropped; nothing of the
//! key is held between slices.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use faraday_bip::vanity::Kind;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, Search, SearchDial, SearchFound, Searched, StopSearch};
use faraday_kernel::{AtLock, ChangeId, Effects, Job, JobKind, KeyId, plain_at_lock};
use faraday_keys::Keys;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::{Msg, Out, State};

/// The job that searches.
pub(crate) const SEARCH: JobKind = JobKind("session.search");

/// Candidates one round tests on the account dial: about 100 ms on the device (`main`'s share).
const ACCOUNT_SHARE: u64 = 32;
/// Candidates one round tests for a silent payment code (two derivations each).
const SILENT_SHARE: u64 = 16;
/// Candidates one round tests on the passphrase dial: one PBKDF2 is about a share.
const PASSPHRASE_SHARE: u64 = 1;

/// The search out: its id, the key and what is searched for, the cursor the next slice starts
/// at, and the flag that stops the slice running. No value of the key.
struct Running {
    id: ChangeId,
    key: KeyId,
    dial: SearchDial,
    kind: Kind,
    prefix: Text,
    cursor: u64,
    stop: Arc<AtomicBool>,
}

plain_at_lock!(Running);

impl Running {
    fn stop(self) -> ChangeId {
        self.stop.store(true, Ordering::SeqCst);
        self.id
    }
}

/// The search out. No value: an id, a cursor and a stop flag, which a lock drops (its notice
/// stops the slice first).
#[derive(AtLock, Default)]
pub(crate) struct Searches {
    #[lock(session)]
    out: Option<Running>,
}

/// What one slice's job ends in: the counter the next slice starts at, or the end of the search.
pub enum Slice {
    Next(u64),
    Ended(Searched),
}

/// A slice's input: the change it answers, a view of the key and what is searched for; the words
/// the passphrase dial copied wipe as the slice ends.
struct Work {
    id: ChangeId,
    keys: Keys,
    at: usize,
    dial: SearchDial,
    kind: Kind,
    prefix: Text,
    from: u64,
    stop: Arc<AtomicBool>,
}

fn share(dial: SearchDial, kind: Kind) -> u64 {
    match (dial, kind) {
        (SearchDial::Passphrase, _) => PASSPHRASE_SHARE,
        (SearchDial::Account, Kind::Silent) => SILENT_SHARE,
        (SearchDial::Account, Kind::Script(_)) => ACCOUNT_SHARE,
    }
}

/// The counters a dial can reach, as the progress's total: the account dial's are below 2^31,
/// the passphrase dial's are counted up to what a `u32` holds.
fn counters(dial: SearchDial) -> u32 {
    match dial {
        SearchDial::Account => 1 << 31,
        SearchDial::Passphrase => u32::MAX,
    }
}

/// One slice: costs what one round of `Keys::vanity_grind` costs (about 100 ms on the device, as
/// the other light-lane jobs, 05 §5.1) and answers a find, the end of the counters, or the
/// counter the next slice starts at (`main`'s `ticked`, one tick). The counter the slice starts at
/// goes to `Compute::progress` before the grind.
fn run(work: Work, c: &Compute) -> Msg {
    let Work {
        id,
        keys,
        at,
        dial,
        kind,
        prefix,
        from,
        stop,
    } = work;
    let dial_of = match dial {
        SearchDial::Account => faraday_keys::Dial::Account,
        SearchDial::Passphrase => faraday_keys::Dial::Passphrase,
    };
    let slice = if stop.load(Ordering::SeqCst) || c.stop_asked() {
        Slice::Ended(Searched::Stopped)
    } else {
        // Before the grind, so the running slice shows where it started for its whole run: the
        // runtime's signal is new for each job and a frame reads it only while the job runs.
        c.progress(u32::try_from(from).unwrap_or(u32::MAX), counters(dial));
        match keys.vanity_grind(
            c,
            at,
            dial_of,
            kind,
            prefix.as_str(),
            from,
            share(dial, kind),
        ) {
            None => Slice::Ended(Searched::NoKey),
            Some(round) => match round.find {
                Some(f) => Slice::Ended(Searched::Found(SearchFound {
                    counter: f.counter,
                    account: f.account,
                    address: Text::of(f.address.as_str()),
                    suffix: SecretText::of(f.suffix.as_str()),
                })),
                None if round.tested == 0 => Slice::Ended(Searched::Exhausted),
                None => {
                    let next = from.saturating_add(round.tested);
                    Slice::Next(next)
                }
            },
        }
    };
    Msg::Searched(id, slice)
}

/// The job of the slice that starts at the search's cursor, or why there is none: a key not
/// loaded is no key, and a passphrase search over a key with a passphrase of its own is refused
/// (the view a job gets holds no passphrase; Open, 03 §7.3). The view is made for this slice
/// alone and dropped as it ends.
fn slice_of(state: &State, r: &Running) -> Result<Job<Msg>, Searched> {
    let keys = state.store.keys();
    let (place, info) = state
        .store
        .place(r.key)
        .and_then(|i| Some((i, keys.info(i)?)))
        .ok_or(Searched::NoKey)?;
    let (view, at) = match r.dial {
        SearchDial::Account => (keys.job_view(), place),
        SearchDial::Passphrase if info.has_passphrase => return Err(Searched::Passphrased),
        SearchDial::Passphrase => (keys.compare_view(Some(place)).ok_or(Searched::NoKey)?, 0),
    };
    Ok(Job::new(
        SEARCH,
        Work {
            id: r.id,
            keys: view,
            at,
            dial: r.dial,
            kind: r.kind,
            prefix: r.prefix.clone(),
            from: r.cursor,
            stop: Arc::clone(&r.stop),
        },
        run,
    ))
}

/// The search out, if any, is stopped and answered `Stopped`, so its job's result is dropped when
/// it comes.
pub(crate) fn replaced(state: &mut State) -> Effects<Msg, Out> {
    match state.search.out.take() {
        Some(r) => crate::update::answer(r.stop(), session::Done::Search(Searched::Stopped)),
        None => Effects::none(),
    }
}

/// A stop: the search out is stopped and answered; the stop itself is answered.
pub(crate) fn stop(state: &mut State, id: ChangeId, _: StopSearch) -> Effects<Msg, Out> {
    replaced(state).and(crate::update::answer(id, session::Done::StopSearch(())))
}

/// A moving session takes no search; one still out is stopped.
pub(crate) fn moving(state: &mut State, id: ChangeId) -> Effects<Msg, Out> {
    replaced(state).and(crate::update::answer(
        id,
        session::Done::Search(Searched::Moving),
    ))
}

/// The search out is stopped and answered if it is over `key`: the key is gone, and the search
/// goes with it (`main` ground nothing once its key was gone).
pub(crate) fn key_gone(state: &mut State, key: KeyId) -> Effects<Msg, Out> {
    if state.search.out.as_ref().is_some_and(|r| r.key == key) {
        replaced(state)
    } else {
        Effects::none()
    }
}

/// The change: the passphrase dial is refused in Practice (`main` refused it there); a key not
/// loaded is refused as no key, and a passphrase search over a key with a passphrase of its own
/// is refused; else the first slice. A search still out is stopped and answered at once,
/// whatever this one's outcome.
pub(crate) fn start(
    state: &mut State,
    id: ChangeId,
    change: Search,
    practice: bool,
) -> Effects<Msg, Out> {
    let older = replaced(state);
    let Search {
        key,
        dial,
        kind,
        prefix,
        from,
    } = change;
    if practice && dial == SearchDial::Passphrase {
        return older.and(crate::update::answer(
            id,
            session::Done::Search(Searched::Practice),
        ));
    }
    let running = Running {
        id,
        key,
        dial,
        kind,
        prefix,
        cursor: from,
        stop: Arc::new(AtomicBool::new(false)),
    };
    match slice_of(state, &running) {
        Err(why) => older.and(crate::update::answer(id, session::Done::Search(why))),
        Ok(job) => {
            state.search.out = Some(running);
            older.job(job)
        }
    }
}

/// A lock stopped at the seal: the job it dropped never answers (05 §7.2), so the search is
/// answered `Stopped` here.
pub(crate) fn stopped(state: &mut State) -> Effects<Msg, Out> {
    replaced(state)
}

/// A slice ended: unless a stop, a newer search, a removal or a lock answered the search
/// already, the next slice starts from its counter, or the search is answered.
pub(crate) fn searched(state: &mut State, id: ChangeId, slice: Slice) -> Effects<Msg, Out> {
    let Some(mut running) = state.search.out.take_if(|r| r.id == id) else {
        return Effects::none();
    };
    let answer = match slice {
        Slice::Ended(answer) => answer,
        Slice::Next(cursor) => {
            running.cursor = cursor;
            match slice_of(state, &running) {
                Ok(job) => {
                    state.search.out = Some(running);
                    return Effects::none().job(job);
                }
                Err(why) => why,
            }
        }
    };
    crate::update::answer(id, session::Done::Search(answer))
}
