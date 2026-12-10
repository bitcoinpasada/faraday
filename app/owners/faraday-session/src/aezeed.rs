//! `ReadAezeed`, `StopAezeed`, `ForgetAezeed`: an LND aezeed read as Convert's source (03 §7.3;
//! `main`'s `Lightning::aezeed_read` and `Faraday::choose_aezeed`).
//!
//! The owner builds the job (A35). The typed words are read here into word numbers and the words
//! and the passphrase are moved into the job, which wipes them as it ends. The result comes back
//! as the job's own read and is held by `Keys::aezeed_hold` as the source of a conversion, never
//! as a key of the session. The owner keeps only the id of the read out: a stop, a newer read, a
//! moving session and a lock answer it `Stopped`, and the job's late result is dropped.

use faraday_bip::bip39::Language;
use faraday_crypto::Zeroizing;
use faraday_kernel::session::{self, AezeedRefusal, ForgetAezeed, ReadAezeed, StopAezeed};
use faraday_kernel::{AtLock, ChangeId, Ctx, Effects, Job, JobKind, plain_at_lock};
use faraday_keys::lightning::{AEZEED_WORDS, AezeedJob, AezeedRead};

use crate::{Msg, Out, State};
use faraday_kernel::medium::stick_in_the_way;

/// The job that stretches the aezeed's passphrase and opens the words.
pub(crate) const AEZEED: JobKind = JobKind("session.aezeed");

/// The read out: its id, no value.
struct Running(ChangeId);

plain_at_lock!(Running);

/// The aezeed read out, if any. No value: an id, which a lock drops (its notice stops the read
/// first); what is held lives in the key store and goes at a lock with the keys.
#[derive(AtLock, Default)]
pub(crate) struct Aezeeds {
    #[lock(session)]
    out: Option<Running>,
}

/// Costs what an aezeed read costs: a scrypt stretch of the passphrase, AEZ's decryption of the
/// words and a master key. The read, its inputs wiped as it ends.
fn run(work: (ChangeId, AezeedJob), c: &faraday_crypto::work::Compute) -> Msg {
    let (id, job) = work;
    Msg::AezeedRead(id, job.run(c))
}

/// Why typed words are no aezeed's: their number, or the place (from 1) of one not on the list.
pub(crate) enum Unread {
    /// The words are not 24 (their number is told).
    Count(usize),
    /// The word at this place (from 1) is not on the list.
    NotInList(usize),
}

/// The word numbers of the typed words, as `main`'s entry read them: 24 words, each on the list.
/// Also Lightning node key's (`crate::node`).
pub(crate) fn numbers(typed: &str) -> Result<Zeroizing<[u16; AEZEED_WORDS]>, Unread> {
    let words: Vec<&str> = typed.split_whitespace().collect();
    if words.len() != AEZEED_WORDS {
        return Err(Unread::Count(words.len()));
    }
    let mut out = Zeroizing::new([0u16; AEZEED_WORDS]);
    for (k, (slot, word)) in out.iter_mut().zip(&words).enumerate() {
        *slot = Language::English
            .index_of(word)
            .ok_or(Unread::NotInList(k + 1))?;
    }
    Ok(out)
}

/// The read out, if any, is answered `Stopped`, so its job's result is dropped when it comes.
fn replaced(state: &mut State) -> Effects<Msg, Out> {
    match state.aezeed.out.take() {
        Some(Running(id)) => {
            crate::update::answer(id, session::Done::ReadAezeed(Err(AezeedRefusal::Stopped)))
        }
        None => Effects::none(),
    }
}

/// A lock or a stick arriving: the read out is answered `Stopped`.
pub(crate) fn stopped(state: &mut State) -> Effects<Msg, Out> {
    replaced(state)
}

/// A stop: the read out is answered; the stop itself is answered.
pub(crate) fn stop(state: &mut State, id: ChangeId, _: StopAezeed) -> Effects<Msg, Out> {
    replaced(state).and(crate::update::answer(id, session::Done::StopAezeed(())))
}

/// A forget: the read out is answered `Stopped` and the aezeed held is wiped and dropped.
pub(crate) fn forget(state: &mut State, id: ChangeId, _: ForgetAezeed) -> Effects<Msg, Out> {
    let older = replaced(state);
    state.store.keys_mut().aezeed_forget();
    older.and(crate::update::answer(id, session::Done::ForgetAezeed(())))
}

/// A moving session takes no read; one still out is answered `Stopped`.
pub(crate) fn moving(state: &mut State, id: ChangeId) -> Effects<Msg, Out> {
    replaced(state).and(crate::update::answer(
        id,
        session::Done::ReadAezeed(Err(AezeedRefusal::Moving)),
    ))
}

/// A read: the words are read, then they and the passphrase are moved into the job. A read still
/// out is answered `Stopped` whatever this one's outcome, so the newer ask is the only one left.
pub(crate) fn read(
    state: &mut State,
    id: ChangeId,
    change: ReadAezeed,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let older = replaced(state);
    // As `main` opened the aezeed entry only when keys may load: a stick in the way or a
    // self-test not yet passed refuses before any work, and the words are dropped unread.
    let refusal = if let Some(noun) = stick_in_the_way(cx.view.facts) {
        Some(faraday_text::Text::fill(
            faraday_strings::EN.stick_keys_keys_load,
            &[noun],
        ))
    } else if !cx.view.facts.may_load_keys() {
        Some(faraday_text::Text::of(
            faraday_strings::EN.vault_load_after_selftest,
        ))
    } else {
        None
    };
    if let Some(line) = refusal {
        return older.and(crate::update::answer(
            id,
            session::Done::ReadAezeed(Err(AezeedRefusal::Refused(line))),
        ));
    }
    let ReadAezeed { words, passphrase } = change;
    let words = match numbers(words.as_str()) {
        Ok(words) => words,
        Err(why) => {
            let why = match why {
                Unread::Count(n) => AezeedRefusal::Count(n),
                Unread::NotInList(k) => AezeedRefusal::NotInList(k),
            };
            return older.and(crate::update::answer(
                id,
                session::Done::ReadAezeed(Err(why)),
            ));
        }
    };
    let job = state.store.keys().aezeed_seed_job(&words, passphrase);
    state.aezeed.out = Some(Running(id));
    older.job(Job::new(AEZEED, (id, job), run))
}

/// The job's read arrived: dropped, and wiped, unless it is the one out; else held as the source
/// and answered with the fingerprint of its seed, or the keys' refusal, worded.
pub(crate) fn read_done(state: &mut State, id: ChangeId, read: AezeedRead) -> Effects<Msg, Out> {
    if state.aezeed.out.as_ref().map(|r| r.0) != Some(id) {
        return Effects::none();
    }
    state.aezeed.out = None;
    let held = state
        .store
        .keys_mut()
        .aezeed_hold(read)
        .map_err(AezeedRefusal::Refused);
    crate::update::answer(id, session::Done::ReadAezeed(held))
}
