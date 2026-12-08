//! Words in a file or typed: the first byte picks the language, the rest
//! is text for `Mnemonic::parse`, for the typed reading (each word matched
//! on its list by `faraday_word_grid::typed_index`,
//! `app/parts/faraday-word-grid/src/words.rs`, then the words taken as a
//! mnemonic by `faraday_keys::words::from_indices`) and for
//! `faraday_intake::file_words`, which strips notes and numbering first.
//! The other word lists are reached the same way, one language at a time.

#![no_main]

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_crypto::work::Compute;
use faraday_word_grid::typed_index;
use libfuzzer_sys::fuzz_target;

/// The typed words as a mnemonic in `lang`, when every one is a word.
fn typed_mnemonic(lang: Language, typed: &str) -> Option<Mnemonic> {
    let idx = typed
        .split_whitespace()
        .map(|w| typed_index(lang, w))
        .collect::<Option<Vec<u16>>>()?;
    faraday_keys::words::from_indices(lang, &idx).ok()
}

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let lang = Language::ALL[usize::from(first) % Language::ALL.len()];
    let c = Compute::unchecked();
    let _ = Mnemonic::parse(&c, lang, text);
    let _ = typed_mnemonic(lang, text);
    let words = faraday_intake::file_words(text);
    let _ = typed_mnemonic(lang, &words);
});
