//! `WithPassphrase`: the key a loaded key's words and a typed passphrase make (03 §7.3).
//!
//! The owner builds the job (A35): `Keys::passphrase_job` copies the key's words for the job's time
//! and takes the passphrase in; the worker parses, stretches and makes the master key; the answer
//! comes back whole as `KeysLoaded`, and the store adds it as `AddLoaded` adds a vault's keys, so
//! the stick, Practice, network and duplicate refusals are the store's own. Nothing is kept: the
//! words and the passphrase wipe as the job ends, and a lock that comes first drops the answer.

use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, PassphraseThen, PassphrasedKey, WithPassphrase};
use faraday_kernel::{ChangeId, Effects, Job, JobKind};
use faraday_keys::Refusal;
use faraday_keys::job::{KeysLoaded, PassphraseJob};
use faraday_text::Text;

use crate::{Msg, Out, State};

/// The job that works out the key a held key's words and a typed passphrase make.
pub(crate) const WITH_PASSPHRASE: JobKind = JobKind("session.with_passphrase");

/// The job's input: the change it answers, what is to be done with the key, and the job the key
/// store built; all wiped as the job ends.
struct Work {
    id: ChangeId,
    then: PassphraseThen,
    job: PassphraseJob,
}

/// Costs a parse of the words, a PBKDF2 (BIP 39's 2048 rounds of HMAC-SHA512) and an
/// elliptic-curve multiplication.
fn run(work: Work, c: &Compute) -> Msg {
    Msg::Passphrased(work.id, work.then, work.job.run(c))
}

/// The change: a refusal answered with no job for a key not loaded or without words (`main`'s
/// `add_with_passphrase` refused it as `Words`), else the job.
pub(crate) fn start(state: &mut State, id: ChangeId, change: WithPassphrase) -> Effects<Msg, Out> {
    let WithPassphrase {
        key,
        passphrase,
        then,
    } = change;
    let keys = state.store.keys();
    let job = keys.position_of(key).and_then(|i| {
        let named = keys.info(i).map(|k| k.display_name()).unwrap_or_default();
        let label = Text::fill(faraday_strings::EN.seed_read_key_passphrase, &[&named]);
        keys.passphrase_job(i, passphrase, label.as_str())
    });
    match job {
        None => crate::update::answer(
            id,
            session::Done::WithPassphrase(Err(Refusal::Words(Text::of("")))),
        ),
        Some(job) => {
            state.pass_job_out(id);
            Effects::none().job(Job::new(WITH_PASSPHRASE, Work { id, then, job }, run))
        }
    }
}

/// A lock stopped at the seal: the jobs it dropped never answer (05 §7.2), so each is answered
/// with a refusal and the part that asked ends its wait.
pub(crate) fn stopped(state: &mut State) -> Effects<Msg, Out> {
    let mut fx = Effects::none();
    for id in state.pass_jobs_stopped() {
        fx = fx.and(crate::update::answer(
            id,
            session::Done::WithPassphrase(Err(Refusal::Moving)),
        ));
    }
    fx
}

/// The job ended. `Fingerprint` answers the key's fingerprint; `Add` adds the key beside the
/// loaded one, and a key already held answers its own handle.
pub(crate) fn made(
    state: &mut State,
    id: ChangeId,
    then: PassphraseThen,
    loaded: KeysLoaded,
    cx: &faraday_kernel::Ctx<'_>,
) -> Effects<Msg, Out> {
    state.pass_job_done(id);
    let done = |made| crate::update::answer(id, session::Done::WithPassphrase(made));
    let Some(fingerprint) = loaded.fingerprints().first().copied() else {
        let why = loaded
            .first_refusal()
            .cloned()
            .unwrap_or_else(|| Refusal::Words(Text::of("")));
        return done(Err(why));
    };
    match then {
        PassphraseThen::Fingerprint => done(Ok(PassphrasedKey {
            fingerprint,
            key: None,
            new: false,
        })),
        PassphraseThen::Add => {
            if state.moving() {
                return done(Err(Refusal::Moving));
            }
            let (ids, refused) = state.store.add_loaded(cx.compute, loaded);
            if let Some(key) = ids.first().copied() {
                state.changed();
                let fx = done(Ok(PassphrasedKey {
                    fingerprint,
                    key: Some(key),
                    new: true,
                }));
                return fx
                    .out(crate::update::said(session::Changed::KeyCame(key)))
                    .and(crate::update::forged(state, cx));
            }
            // Already held: the key the refusal names is the one the passphrase made.
            match (state.store.id_of(fingerprint), refused.first()) {
                (Some(key), Some(Refusal::Duplicate(_))) => done(Ok(PassphrasedKey {
                    fingerprint,
                    key: Some(key),
                    new: false,
                })),
                (_, Some(why)) => done(Err(why.clone())),
                (_, None) => done(Err(Refusal::Words(Text::of("")))),
            }
        }
    }
}
