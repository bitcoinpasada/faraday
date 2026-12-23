//! An application part: a GPG key's paperkey typed back against its public key
//! (`docs/GPG-PAPERKEY.md` §4, §6): what the certificate states, the lines being typed and
//! checked, and why one was not taken. What a card shows of them is `faraday_present::paperkey`.
//!
//! The restore is the backup flow's; the GPG keys' page reads the certificates and says why one is
//! not restored. What begins a restore, what asks the camera and where the key restored is kept are
//! the owner's: `Live::finish` gives the key to whoever asked.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod certificate;
mod fault;
mod lines;
#[cfg(test)]
mod tests;

pub use certificate::{RestoreFrom, local_secs};
pub use fault::Fault;
pub use lines::Live;
