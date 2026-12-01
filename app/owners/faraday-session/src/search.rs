//! `Search`: a vanity search over a loaded key (03 §7.3). `main`'s vanity grind
//! (`faraday-core` `vanity/mod.rs` `tick`), which tested a budget of candidates a tick, run here as
//! one stoppable job that goes round after round until a find, the end of the counters or a stop.
//!
//! The owner builds the job (A35). The account dial reads the key's master behind the same `Arc`
//! (`Keys::job_view`, no words); the passphrase dial reads a copy of the key's words for the job's
//! time (`Keys::compare_view`, wiped as the job ends). The owner keeps the id of the search out
//! and the flag that stops its job, never a value: the find (its suffix a `SecretText`) goes to the
//! asker in the answer. A stop, a newer search, a moving session and a lock answer the search
//! `Stopped` at once and its job's late result is dropped.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use faraday_bip::vanity::Kind;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, Found, Search, SearchDial, Searched, StopSearch};
use faraday_kernel::{AtLock, ChangeId, Effects, Job, JobKind, plain_at_lock};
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

/// The search out: its id and the flag that stops its job.
struct Running {
    id: ChangeId,
    stop: Arc<AtomicBool>,
}

plain_at_lock!(Running);

impl Running {
    fn stop(self) -> ChangeId {
        self.stop.store(true, Ordering::SeqCst);
        self.id
    }
}

/// The search out. No value: an id and a stop flag, which a lock drops (its notice stops the job
/// first).
#[derive(AtLock, Default)]
pub(crate) struct Searches {
    #[lock(session)]
    out: Option<Running>,
}

/// The job's input: the change it answers, a view of the key and what is searched for; the words
/// the passphrase dial copied wipe as the job ends.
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

/// Costs what `Keys::vanity_grind` costs, a round at a time until a find, the end of the
/// counters or a stop: a round that tested nothing found every counter tried (`main`'s `ticked`).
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
    let mut cursor = from;
    let answer = loop {
        if stop.load(Ordering::SeqCst) || c.stop_asked() {
            break Searched::Stopped;
        }
        let Some(round) = keys.vanity_grind(
            c,
            at,
            dial_of,
            kind,
            prefix.as_str(),
            cursor,
            share(dial, kind),
        ) else {
            break Searched::NoKey;
        };
        if let Some(f) = round.find {
            break Searched::Found(Found {
                counter: f.counter,
                account: f.account,
                address: Text::of(f.address.as_str()),
                suffix: SecretText::of(f.suffix.as_str()),
            });
        }
        if round.tested == 0 {
            break Searched::Exhausted;
        }
        cursor = cursor.saturating_add(round.tested);
    };
    Msg::Searched(id, answer)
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

/// The change: a key not loaded is refused as no key, and a passphrase search over a key with a
/// passphrase of its own is refused (the view a job gets holds no passphrase); else the job. A
/// search still out is stopped and answered at once, whatever this one's outcome.
pub(crate) fn start(state: &mut State, id: ChangeId, change: Search) -> Effects<Msg, Out> {
    let older = replaced(state);
    let Search {
        key,
        dial,
        kind,
        prefix,
        from,
    } = change;
    let keys = state.store.keys();
    let made = match state
        .store
        .place(key)
        .and_then(|i| Some((i, keys.info(i)?)))
    {
        None => Err(Searched::NoKey),
        Some((place, _)) if dial == SearchDial::Account => Ok((keys.job_view(), place)),
        Some((_, info)) if info.has_passphrase => Err(Searched::Passphrased),
        Some((place, _)) => keys
            .compare_view(Some(place))
            .map(|view| (view, 0))
            .ok_or(Searched::NoKey),
    };
    let (view, at) = match made {
        Ok(made) => made,
        Err(why) => {
            return older.and(crate::update::answer(id, session::Done::Search(why)));
        }
    };
    let stop = Arc::new(AtomicBool::new(false));
    state.search.out = Some(Running {
        id,
        stop: Arc::clone(&stop),
    });
    older.job(Job::new(
        SEARCH,
        Work {
            id,
            keys: view,
            at,
            dial,
            kind,
            prefix,
            from,
            stop,
        },
        run,
    ))
}

/// A lock stopped at the seal: the job it dropped never answers (05 §7.2), so the search is
/// answered `Stopped` here.
pub(crate) fn stopped(state: &mut State) -> Effects<Msg, Out> {
    replaced(state)
}

/// The job ended: answered unless a stop, a newer search or a lock answered it already.
pub(crate) fn searched(state: &mut State, id: ChangeId, answer: Searched) -> Effects<Msg, Out> {
    if state.search.out.as_ref().map(|r| r.id) != Some(id) {
        return Effects::none();
    }
    state.search.out = None;
    crate::update::answer(id, session::Done::Search(answer))
}
