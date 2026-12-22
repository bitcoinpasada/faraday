//! The integration tests of faraday-kef: Krux's encrypted codes opened and made (`kef`), and its
//! readers handed damaged ones (`hostile`).
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

mod hostile;
mod kef;
