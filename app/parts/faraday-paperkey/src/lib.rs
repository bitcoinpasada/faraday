//! An application part: a GPG key's paperkey typed back against its public key
//! (`docs/GPG-PAPERKEY.md` §4, §6): what the certificate states, the lines being typed and
//! checked, why one was not taken, and the blocks of a card that say so.
//!
//! Shared by the GPG keys' page and the backup flow. What begins a restore, what asks the camera
//! and where the key restored is kept are the owner's: the presses are given to the blocks, and
//! `Live::finish` gives the key to whoever asked.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod certificate;
mod fault;
mod lines;
mod present;

pub use certificate::RestoreFrom;
pub use fault::Fault;
pub use lines::Live;
pub use present::{Presses, fault_text, head_blocks, line_blocks, local_secs};
