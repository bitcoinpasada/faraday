//! An application part: a text field, its caret and selection, invisible characters.
//! Section 09 §4.3: `State` (fields private), `Msg`, `Press`, `update`, a `Read<'s>` view for its
//! owner's `present`, and `AtLock` for `State`.
//!
//! The field holds its text in `SecretText` alone: never `Clone`, never printed, wiped by a clear,
//! a lock and a drop. The owner drives it with `Msg`: a key, a pointer press. Shift with a caret key, and
//! Up and Down, come as the press that puts the caret there: the runtime knows where the last
//! frame drew the characters (`FrameOut::step_at`). Which field typing goes to is the owner's call (`main`'s `typing_target`), and
//! so are the screen's own keys: Enter, Escape and a paste come back as [`Last`].

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod edit;
mod plain;
mod read;
mod rules;
mod state;
#[cfg(test)]
mod tests;
mod update;
pub mod visible;
mod window;

pub use edit::Edit;
pub use plain::Plain;
pub use read::Read;
pub use rules::{Chars, Refused, Rules};
pub use state::{Last, State};
pub use update::{Msg, Press, update};
pub use window::WINDOW;
