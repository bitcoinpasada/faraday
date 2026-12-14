//! Krux's encrypted code: the open, the seal and the timed run, as jobs the session builds
//! (A35; `docs/KEF.md` §7.2, `main`'s `Faraday::kef_open`, `kef_seal`, `kef_time_start`), and
//! the open that checks a code made from a key, answered with a yes or a no (`CheckKef`).
//!
//! The change's secrets (the passphrase forms, the plaintext, the loaded key's entropy) are moved
//! into the job, which wipes them as it ends. The session keeps only the id of each ask out and
//! the flag that stops its job: never a value. An answer carries its ask's id and is delivered
//! only while that ask is the one out; a stop, a newer ask, a stick arriving and a lock answer
//! the ask `Stopped` and the job's late result is dropped.

use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{
    self, CheckKef, KefId, KefJob, KefOpened, KefRefusal, KefTime, OpenFailure, OpenKef,
    SealFailure, SealFrom, SealKef, StopKef,
};
use faraday_kernel::{AtLock, ChangeId, Ctx, Effects, Job, JobKind, KeyId, plain_at_lock};
use faraday_keys::kef::{Envelope, OpenError, OpenJob, Progress, SealError, SealJob, Sealing};
use faraday_port::bytes::Bytes;

use crate::{Msg, Out, State};
use faraday_kernel::medium::stick_in_the_way;

/// The job that opens a code.
pub(crate) const KEF_OPEN: JobKind = JobKind("session.kef_open");
/// The job that seals a code.
pub(crate) const KEF_SEAL: JobKind = JobKind("session.kef_seal");
/// The short timed run.
pub(crate) const KEF_TIME: JobKind = JobKind("session.kef_time");

/// The rounds of the timed run (`main`'s `TIMED_ROUNDS`).
const TIMED_ROUNDS: u32 = 50_000;

/// An open or a seal out: its id and the progress that stops its job. An open that checks a
/// code made from a key names the key (public), and is answered with a yes or a no.
struct Running {
    id: ChangeId,
    progress: Arc<Progress>,
    against: Option<KeyId>,
}

/// The timed run out: its id, the flag that stops it and the clock's reading when it started.
struct Timing {
    id: ChangeId,
    stop: Arc<AtomicBool>,
    from_ms: u64,
}

plain_at_lock!(Running, Timing);

/// The Krux jobs out. No value: ids and stop flags, which a lock drops (its notice stops the
/// jobs first).
#[derive(AtLock, Default)]
pub(crate) struct Kef {
    #[lock(session)]
    open: Option<Running>,
    #[lock(session)]
    seal: Option<Running>,
    #[lock(session)]
    time: Option<Timing>,
}

impl Running {
    fn stop(self) -> ChangeId {
        self.progress.cancel();
        self.id
    }
}

impl Timing {
    fn stop(self) -> ChangeId {
        self.stop.store(true, Ordering::SeqCst);
        self.id
    }
}

/// What the job's input holds: the open jobs to try in turn, the first that opens answers.
struct OpenWork {
    id: ChangeId,
    jobs: Vec<OpenJob>,
}

/// Costs a PBKDF2 of the envelope's count for each form tried: the first form that opens, else
/// a failure; a stop ends it at once.
fn run_open(work: OpenWork, c: &Compute) -> Msg {
    let OpenWork { id, jobs } = work;
    for job in jobs {
        match job.run(c) {
            Ok(mut opened) => {
                let plaintext = Bytes::new(core::mem::take(&mut *opened.plaintext));
                let retried = opened.retried;
                return Msg::KefOpened(id, Ok(KefOpened { plaintext, retried }));
            }
            Err(OpenError::Cancelled) => return Msg::KefOpened(id, Err(OpenFailure::Stopped)),
            Err(OpenError::Failed) => {}
        }
    }
    Msg::KefOpened(id, Err(OpenFailure::Failed))
}

/// Costs a PBKDF2 of the count's rounds.
fn run_seal(work: (ChangeId, SealJob), c: &Compute) -> Msg {
    let (id, job) = work;
    Msg::KefSealed(
        id,
        match job.run(c) {
            Ok(code) => Ok(code),
            Err(SealError::Cancelled) => Err(SealFailure::Stopped),
            Err(e) => Err(SealFailure::Sealing(e)),
        },
    )
}

/// Costs a PBKDF2 of [`TIMED_ROUNDS`] rounds: whether it ran to its end.
fn run_time(work: (ChangeId, Arc<AtomicBool>), c: &Compute) -> Msg {
    let (id, stop) = work;
    let ran =
        faraday_crypto::pbkdf2_hmac_sha256_block(c, b"timing", b"run", TIMED_ROUNDS, &mut |_| {
            !stop.load(Ordering::SeqCst) && !c.stop_asked()
        })
        .is_some();
    Msg::KefTimed(id, ran)
}

/// Why the session refuses a secret now, before any work.
fn refused(state: &State, cx: &Ctx<'_>) -> Option<KefRefusal> {
    if state.moving() {
        Some(KefRefusal::Moving)
    } else if stick_in_the_way(cx.view.facts).is_some() {
        Some(KefRefusal::Stick)
    } else if !cx.view.facts.may_load_keys() {
        Some(KefRefusal::SelfTest)
    } else {
        None
    }
}

/// The time run out is stopped and answered `None`: an open or a seal stops it as it starts.
fn stop_time(state: &mut State) -> Effects<Msg, Out> {
    match state.kef.time.take() {
        Some(t) => crate::update::answer(t.stop(), session::Done::KefTime(None)),
        None => Effects::none(),
    }
}

/// The open out, if any, is stopped and answered `Stopped`, so its job's result is dropped.
fn stop_open(state: &mut State) -> Effects<Msg, Out> {
    match state.kef.open.take() {
        Some(r) => {
            let against = r.against;
            open_answer(r.stop(), against, OpenFailure::Stopped)
        }
        None => Effects::none(),
    }
}

/// The answer to an open or a check that did not open: each ask's own kind.
fn open_answer(id: ChangeId, against: Option<KeyId>, why: OpenFailure) -> Effects<Msg, Out> {
    match against {
        None => crate::update::answer(id, session::Done::OpenKef(Err(why))),
        Some(_) => crate::update::answer(id, session::Done::CheckKef(Err(why))),
    }
}

/// The seal out, if any, is stopped and answered `Stopped`.
fn stop_seal(state: &mut State) -> Effects<Msg, Out> {
    match state.kef.seal.take() {
        Some(r) => {
            crate::update::answer(r.stop(), session::Done::SealKef(Err(SealFailure::Stopped)))
        }
        None => Effects::none(),
    }
}

/// Every Krux job out is stopped and answered: a lock or a stick arriving.
pub(crate) fn stopped(state: &mut State) -> Effects<Msg, Out> {
    stop_open(state).and(stop_seal(state)).and(stop_time(state))
}

/// A stop: the job named is stopped and answered; the stop itself is answered.
pub(crate) fn stop(state: &mut State, id: ChangeId, change: StopKef) -> Effects<Msg, Out> {
    let stopped = match change.0 {
        KefJob::Open => stop_open(state),
        KefJob::Seal => stop_seal(state),
        KefJob::Timing => stop_time(state),
    };
    stopped.and(crate::update::answer(id, session::Done::StopKef(())))
}

/// An open: the forms are moved into one job each, tried in turn. An open still out is stopped
/// and answered `Stopped` whatever this one's outcome, so the newer ask is the only one left.
pub(crate) fn open(
    state: &mut State,
    id: ChangeId,
    change: OpenKef,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let OpenKef { envelope, forms } = change;
    start_open(state, id, (envelope, forms), None, cx)
}

/// A check of a code made from a key: the open is an [`open`]'s, refused at once when the key is
/// not loaded; its answer is compared with the key's seed when the job ends ([`opened`]).
pub(crate) fn check(
    state: &mut State,
    id: ChangeId,
    change: CheckKef,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let CheckKef {
        envelope,
        forms,
        key,
    } = change;
    start_open(state, id, (envelope, forms), Some(key), cx)
}

/// The open's job, for an open or a check: an open still out is stopped and answered first.
fn start_open(
    state: &mut State,
    id: ChangeId,
    (envelope, forms): (Envelope, Vec<Bytes>),
    against: Option<KeyId>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let older = stop_open(state).and(stop_time(state));
    let why = refused(state, cx).or_else(|| {
        against
            .is_some_and(|key| state.store.place(key).is_none())
            .then_some(KefRefusal::NoKey)
    });
    if let Some(why) = why {
        return older.and(open_answer(id, against, OpenFailure::Refused(why)));
    }
    let progress = Arc::new(Progress::default());
    let jobs = jobs_of(envelope, forms, &progress);
    state.kef.open = Some(Running {
        id,
        progress: Arc::clone(&progress),
        against,
    });
    older.job(Job::new(KEF_OPEN, OpenWork { id, jobs }, run_open))
}

/// One job per form, each with the envelope and the one progress.
fn jobs_of(envelope: Envelope, forms: Vec<Bytes>, progress: &Arc<Progress>) -> Vec<OpenJob> {
    forms
        .into_iter()
        .map(|mut form| {
            let pass = Zeroizing::new(core::mem::take(form.expose_mut()));
            OpenJob::new(pass, envelope.clone(), Arc::clone(progress))
        })
        .collect()
}

/// The open's job ended: answered unless a stop, a newer open or a lock answered it already. A
/// check's plaintext is compared here, inside the key store, with the key's seed as it is loaded
/// now (a key gone since the ask is `NoKey`), and dropped: the answer is a yes or a no.
pub(crate) fn opened(
    state: &mut State,
    id: ChangeId,
    answered: Result<KefOpened, OpenFailure>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(running) = state.kef.open.take_if(|r| r.id == id) else {
        return Effects::none();
    };
    let Some(key) = running.against else {
        return crate::update::answer(id, session::Done::OpenKef(answered));
    };
    let checked = answered.and_then(|opened| match state.store.place(key) {
        Some(i) => Ok(faraday_keys::kef::seed_matches(
            state.store.keys(),
            cx.compute,
            i,
            opened.plaintext.expose(),
        )),
        None => Err(OpenFailure::Refused(KefRefusal::NoKey)),
    });
    crate::update::answer(id, session::Done::CheckKef(checked))
}

/// A seal: the passphrase and what is sealed are moved into the job; a key's entropy is read here
/// and moved too. A seal still out is stopped and answered `Stopped` whatever this one's outcome.
pub(crate) fn seal(
    state: &mut State,
    id: ChangeId,
    change: SealKef,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let older = stop_seal(state).and(stop_time(state));
    let refuse = |why: SealFailure| crate::update::answer(id, session::Done::SealKef(Err(why)));
    if let Some(why) = refused(state, cx) {
        return older.and(refuse(SealFailure::Refused(why)));
    }
    let SealKef {
        passphrase,
        from,
        version,
        id: code_id,
        count,
        iv,
    } = change;
    let keys = state.store.keys();
    let (plaintext, code_id) = match from {
        SealFrom::Plaintext(mut bytes) => match code_id {
            KefId::Bytes(id) => (Zeroizing::new(core::mem::take(bytes.expose_mut())), id),
            KefId::WordsFingerprint => {
                return older.and(refuse(SealFailure::Refused(KefRefusal::NotOffered)));
            }
        },
        SealFrom::Key(key) => {
            let Some(i) = state.store.place(key) else {
                return older.and(refuse(SealFailure::Refused(KefRefusal::NoKey)));
            };
            let Some(entropy) = faraday_keys::kef::seed_plaintext(keys, cx.compute, i) else {
                return older.and(refuse(SealFailure::Refused(KefRefusal::NotOffered)));
            };
            let code_id = match code_id {
                KefId::Bytes(id) => id,
                KefId::WordsFingerprint => match keys.words_fingerprint(cx.compute, i) {
                    Some(fp) => fp.to_hex().to_vec(),
                    None => {
                        return older.and(refuse(SealFailure::Refused(KefRefusal::NotOffered)));
                    }
                },
            };
            (entropy, code_id)
        }
    };
    let progress = Arc::new(Progress::default());
    let how = Sealing {
        version,
        id: &code_id,
        count,
        iv: &iv,
    };
    let pass = Zeroizing::new(passphrase.as_str().as_bytes().to_vec());
    let job = SealJob::new(pass, plaintext, &how, Arc::clone(&progress));
    state.kef.seal = Some(Running {
        id,
        progress,
        against: None,
    });
    older.job(Job::new(KEF_SEAL, (id, job), run_seal))
}

/// The seal's job ended: answered unless a stop, a newer seal or a lock answered it already.
pub(crate) fn sealed(
    state: &mut State,
    id: ChangeId,
    answered: Result<Vec<u8>, SealFailure>,
) -> Effects<Msg, Out> {
    if state.kef.seal.as_ref().map(|r| r.id) != Some(id) {
        return Effects::none();
    }
    state.kef.seal = None;
    crate::update::answer(id, session::Done::SealKef(answered))
}

/// A timed run, once: none starts while an open or a seal is out (it would only slow them), and
/// one still out is stopped and answered `None`.
pub(crate) fn time(state: &mut State, id: ChangeId, _: KefTime, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let older = stop_time(state);
    if state.kef.open.is_some() || state.kef.seal.is_some() {
        return older.and(crate::update::answer(id, session::Done::KefTime(None)));
    }
    let stop = Arc::new(AtomicBool::new(false));
    state.kef.time = Some(Timing {
        id,
        stop: Arc::clone(&stop),
        from_ms: cx.view.clock.now_ms,
    });
    older.job(Job::new(KEF_TIME, (id, stop), run_time).quiet())
}

/// The timed job ended: the milliseconds the clock saw, at least 1, none for a run that was
/// stopped; answered unless a stop or a newer run answered it already.
pub(crate) fn timed(state: &mut State, id: ChangeId, ran: bool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(run) = state.kef.time.take_if(|t| t.id == id) else {
        return Effects::none();
    };
    let ms = ran.then(|| cx.view.clock.now_ms.saturating_sub(run.from_ms).max(1));
    crate::update::answer(id, session::Done::KefTime(ms))
}
