//! A lock stops Krux's seal and open (rule A28).
#![allow(clippy::disallowed_methods)]

use std::sync::Arc;

use faraday_crypto::work::{Compute, Hooks};
use faraday_keys::kef::{Envelope, OpenError, OpenJob, Progress, SealError, SealJob, Sealing};
use zeroize::Zeroizing;

fn compute(stopped: bool) -> Compute {
    Compute::new(Hooks {
        count: |_| {},
        stop: if stopped { || true } else { || false },
        progress: |_, _| {},
    })
}

fn how() -> Sealing<'static> {
    Sealing {
        version: 20,
        id: b"id",
        count: 10_000,
        iv: &[3; 12],
    }
}

fn seal(c: &Compute) -> Result<Vec<u8>, SealError> {
    SealJob::new(
        Zeroizing::new(b"pass".to_vec()),
        Zeroizing::new(vec![7; 16]),
        &how(),
        Arc::new(Progress::default()),
    )
    .run(c)
}

/// Invariant: A job whose run is asked to stop, as a lock asks it, ends without its answer, though its own progress flag was never set.
/// Regression: The seal and the open looked only at their own flag, so a lock waited for the whole PBKDF2.
/// Owner: faraday-keys
#[test]
fn a_seal_and_an_open_end_without_their_answer_when_the_run_is_asked_to_stop() {
    let code = seal(&compute(false)).expect("a code");
    assert!(matches!(seal(&compute(true)), Err(SealError::Cancelled)));
    let envelope: Envelope = faraday_keys::kef::unwrap(&code).expect("an envelope");
    let open = |c: &Compute| {
        OpenJob::new(
            Zeroizing::new(b"pass".to_vec()),
            envelope.clone(),
            Arc::new(Progress::default()),
        )
        .run(c)
    };
    assert!(open(&compute(false)).is_ok());
    assert!(matches!(open(&compute(true)), Err(OpenError::Cancelled)));
}
