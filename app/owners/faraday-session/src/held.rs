//! `HeldIsDigest`: what a held file is to a proof's hash, answered at once for a file up to
//! `JOB_BYTES` and as the session's job above it (`main` hashed such a file in the background).
//!
//! The file is read in place and no byte comes out. The job holds a copy of the file's bytes in a
//! wiping buffer of its own for its time only (as `TakeFile` and the passphrase job's copy of a
//! key's words are), and a lock that comes first answers the change itself.

use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, HeldDigest, HeldHash, HeldIsDigest};
use faraday_kernel::{ChangeId, Effects, Job, JobKind};
use faraday_ots::HashOp;
use faraday_port::bytes::Bytes;

use crate::{Msg, Out, State};

/// The job that hashes a held file over `JOB_BYTES`.
pub(crate) const HELD_HASH: JobKind = JobKind("session.held_hash");

/// The size of a file from which its hash is a job: RIPEMD-160, the slowest of the three, takes
/// 2.6 ms a MiB on a desktop PC in a release build, so 3 MiB is 7.8 ms, as `main` set it.
pub(crate) const JOB_BYTES: usize = 3 << 20;

struct Work {
    id: ChangeId,
    bytes: Bytes,
    kind: HeldHash,
    digest: Vec<u8>,
}

fn op_of(kind: HeldHash) -> HashOp {
    match kind {
        HeldHash::Sha256 => HashOp::Sha256,
        HeldHash::Sha1 => HashOp::Sha1,
        HeldHash::Ripemd160 => HashOp::Ripemd160,
    }
}

/// Costs a pass over `bytes` (`HashOp::digest_whole`): the whole file's hash first, as `main`
/// did, then its text as the digest in hex under SHA-256, which is all `main` read as text.
pub(crate) fn compare(c: &Compute, bytes: &[u8], kind: HeldHash, digest: &[u8]) -> HeldDigest {
    let op = op_of(kind);
    if digest.len() != op.digest_len() {
        return HeldDigest::Neither;
    }
    if op.digest_whole(c, bytes) == digest {
        return HeldDigest::Whole;
    }
    if kind != HeldHash::Sha256 {
        return HeldDigest::Neither;
    }
    let Ok(text) = core::str::from_utf8(bytes) else {
        return HeldDigest::Neither;
    };
    let text = text.trim();
    let want = faraday_crypto::hex::encode_string(digest);
    if text.len() == 64 && text.as_bytes().eq_ignore_ascii_case(want.as_bytes()) {
        HeldDigest::Text
    } else {
        HeldDigest::Neither
    }
}

fn run(work: Work, c: &Compute) -> Msg {
    let Work {
        id,
        bytes,
        kind,
        digest,
    } = work;
    Msg::HeldCompared(id, compare(c, bytes.expose(), kind, &digest))
}

/// Costs a pass over the file when it is at most `JOB_BYTES`, else starts the job that does.
pub(crate) fn start(
    state: &mut State,
    c: &Compute,
    id: ChangeId,
    held: HeldIsDigest,
) -> Effects<Msg, Out> {
    let HeldIsDigest { file, kind, digest } = held;
    match state.files.size_of(file) {
        None => crate::update::answer(id, session::Done::HeldIsDigest(HeldDigest::Gone)),
        Some(n) if n <= JOB_BYTES => crate::update::answer(
            id,
            session::Done::HeldIsDigest(state.files.is_digest(c, file, kind, &digest)),
        ),
        Some(_) => match state.files.copy_for_job(file) {
            None => crate::update::answer(id, session::Done::HeldIsDigest(HeldDigest::Gone)),
            Some(bytes) => {
                state.held_job_out(id);
                Effects::none().job(Job::new(
                    HELD_HASH,
                    Work {
                        id,
                        bytes,
                        kind,
                        digest,
                    },
                    run,
                ))
            }
        },
    }
}

/// A lock stopped at the seal: the jobs it dropped never answer, so each is answered here.
pub(crate) fn stopped(state: &mut State) -> Effects<Msg, Out> {
    let mut fx = Effects::none();
    for id in state.held_jobs_stopped() {
        fx = fx.and(crate::update::answer(
            id,
            session::Done::HeldIsDigest(HeldDigest::Gone),
        ));
    }
    fx
}

/// The job ended: answered unless a lock answered it already.
pub(crate) fn compared(state: &mut State, id: ChangeId, held: HeldDigest) -> Effects<Msg, Out> {
    if !state.held_job_done(id) {
        return Effects::none();
    }
    crate::update::answer(id, session::Done::HeldIsDigest(held))
}
