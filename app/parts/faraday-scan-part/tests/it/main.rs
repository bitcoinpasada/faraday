//! The integration tests of faraday-scan-part, one module per subject.

mod hostile;
#[expect(
    clippy::disallowed_methods,
    reason = "a test reads the repository's vector files"
)]
mod interop_outcomes;
