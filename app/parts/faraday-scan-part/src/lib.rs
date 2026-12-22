//! An application part: the scanner sheet's state: the decoder's parts, the read card,
//! classification.
//! Section 09 §4.3: `State` (fields private), `Msg`, `Press`, `update`, a `Read<'s>` view for its
//! owner's `present`, and `AtLock` for `State`.
//!
//! A code the camera's decoder read comes in as `Msg::Code`; its parts (a multi-part UR, BBQr,
//! numbered parts) are put together here, a secret the scan names is refused, a whole code is
//! classified (`Kind`), and the owner takes what it gave (`State::take_fed`): handed on to the
//! flow that asked for it, or put up as the read card (`State::show`) with the ways over. The
//! part holds no wording: its refusals, notes and kinds are values the owner words.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod card;
mod files;
mod key_file;
mod kind;
mod parts;
mod public;
pub mod said;
mod secret;
mod share;
mod state;
#[cfg(test)]
mod tests;
mod update;
mod words;

pub use card::{Around, Card, Fact, Gone, KRUX_COUNT_ASKED, VaultWay, Way, krux_id};
pub use files::{LineForm, TEXT_MAX, classify, line_form, sheet_holds_secret, text_holds_secret};
pub use key_file::{read_key, read_keys};
pub use kind::{Kind, Piece, Route, asked, loads_a_key};
pub use parts::{Progress, Which};
pub use public::{
    OpenedFile, on_chain, opened_file, picture_files, public_code, public_kind, unknown_kind,
};
pub use secret::{bare_xprv, message_secret_kind, on_a_word_list, secret_kind, secret_text_kind};
pub use state::{
    Fed, Note, Pasted, Receive, State, TOO_FINE_PASSES, TOO_FINE_TENTHS, Whole, Why, opened_kind,
};
pub use update::{Msg, Press, Read, update};
