//! The integration tests of faraday-ots, one module per subject.
#![allow(
    clippy::disallowed_methods,
    reason = "tests mint their own work token; library code does not"
)]

mod hostile;
mod ots;
