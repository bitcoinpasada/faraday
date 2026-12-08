//! An application part: the on-screen word grid and the wordlist pick.
//! Section 09 §4.3: `State` (fields private), `Msg`, `Press`, `update`, a `Read<'s>` view for its
//! owner's `present`, and `AtLock` for `State`.
//!
//! The words of a key typed on a list: on the computer's keyboard into text (the six Latin lists,
//! Tab completing a single match) or on the list's own on-screen keyboard (kana, jamo, pinyin,
//! 注音). Add a key, Check my copy and the making of a key embed it. The words are held in
//! `SecretText` and inline fixed-size arrays alone: never `Clone`, never printed, wiped by a
//! clear, a lock and a drop. The keys that can be pressed (`Read::live`, for every list) are given
//! as characters, which `faraday_present::word_grid` maps to the field's route for the keyboard the
//! screen template raises; the caret is placed by a press on a cell (`Msg::Place`) and moved by
//! Left, Right, Home, End and Delete.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod board;
mod entry;
mod read;
mod state;
#[cfg(test)]
#[global_allocator]
static LEAK: faraday_leak_scan::Leak = faraday_leak_scan::Leak::new();

#[cfg(test)]
mod tests;
mod update;
mod words;

use faraday_bip::bip39::{Language, Script};

pub use board::Board;
pub use entry::{ENTRY_WORDS, Live, MAX_CANDIDATES, MAX_CANDIDATES_HANZI, STRIDE, WordEntry};
pub use read::Read;
pub use state::{Fault, Indices, State};
pub use update::{Msg, Press, update};
pub use words::{WordKey, completion, slip39_completion, typed_candidates, typed_index, word_key};

/// The word counts a BIP-39 key can have.
pub const COUNTS: [u8; 5] = [12, 15, 18, 21, 24];

/// Every BIP-39 list words are typed from, in the order they are offered. The six written in Latin
/// letters are typed on the computer's keyboard as their ASCII fold (`niño` as `nino`); the other
/// four on an on-screen keyboard of their own ([`on_screen`]).
pub const LANGUAGES: [Language; 10] = [
    Language::English,
    Language::Spanish,
    Language::French,
    Language::Italian,
    Language::Czech,
    Language::Portuguese,
    Language::Japanese,
    Language::Korean,
    Language::ChineseSimplified,
    Language::ChineseTraditional,
];

/// Whether a list's words are typed on an on-screen keyboard: kana for Japanese, jamo for Korean,
/// pinyin and 注音 readings for the two Chinese lists.
#[must_use]
pub fn on_screen(lang: Language) -> bool {
    lang.script() != Script::Latin
}
