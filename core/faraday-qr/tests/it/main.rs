//! The integration tests of faraday-qr, one module per subject. The leak
//! test and the CBOR decoder's memory bounds are binaries of their own,
//! each under its own allocator.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a test builds keys and seeds directly and mints its own work token; it is not shipped (docs/KEYS.md)"
)]

mod formats;
mod hostile;
mod interop;

/// A token for the tests' key work (`docs/COMPUTE.md` §3), counting
/// nothing. Cheap.
fn compute() -> faraday_crypto::work::Compute {
    faraday_crypto::work::Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}
