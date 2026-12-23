//! An application part: the Secret out sheet, the text checks (TextCheck), file classification.
//! Section 09 §4.3: `State` (fields private), `Msg`, `Press`, `update`, a `Read<'s>` view for its
//! owner's `present`, and `AtLock` for `State`.
//!
//! Public files go to the Outbox as they are. A secret goes into the open vault and leaves only
//! inside the vault file; only once the person has held "save without encryption" does one go to
//! the Outbox as a plain file. `classify` says what a file holds and `exposure` who may read it;
//! `check` says whether a text holds a secret.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

#[cfg(test)]
mod forms_tests;
mod kind;
mod other_forms;
mod state;
#[cfg(test)]
mod tests;
mod text_check;
mod update;

pub use faraday_kernel::{Ack, Keep, Plain, SecretFile, SecretOut, Then};
pub use faraday_scan_part::{
    TEXT_MAX, Whole, classify, picture_files, public_code, read_key, read_keys, sheet_holds_secret,
    text_holds_secret,
};
pub use kind::{Exposure, SecretKind, exposure, may_be_secret};
pub use other_forms::{plain_among_holds_secret, reads_otherwise_as_secret};
pub use state::{Answer, Finished, InVault, Read, State};
pub use text_check::{MAX_TEXT, TextCheck, check, without_invisible};
pub use update::{Msg, Press, look_in_vault, update};
