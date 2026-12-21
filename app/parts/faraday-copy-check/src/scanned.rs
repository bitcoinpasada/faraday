//! A scanned copy against a key's words: the one comparison Back up's copy item and a key's
//! details' Scan my copy answer by.

use faraday_kernel::Ctx;

use crate::copy_indices;

/// What a SeedQR the camera read says against a key's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scanned {
    /// Every word is the key's.
    Matches,
    /// The copy reads and its first word that differs is this one, counting from one.
    WrongWord(usize),
    /// The copy is a whole seed of its own, not this one copied wrong.
    AnotherSeed,
    /// The code is no SeedQR, or the key has no words to set it against.
    NotSeedQr,
}

/// Costs a parse of the key's words. The code the camera read (a Standard SeedQR's digits or a
/// Compact SeedQR's bytes), compared word by word with the key at `place` in the key store, never
/// loaded: the one comparison of a scanned copy, which Back up's copy item and a key's details'
/// Scan my copy both answer by.
#[must_use]
pub fn scanned(code: &[u8], place: usize, cx: &Ctx<'_>) -> Scanned {
    let read = copy_indices(code).and_then(|typed| {
        cx.view
            .session
            .keys()
            .words_match(cx.compute, place, typed.as_slice())
    });
    match read {
        Some(faraday_keys::CopyCheck::Matches) => Scanned::Matches,
        Some(faraday_keys::CopyCheck::WrongWord(k)) => Scanned::WrongWord(k),
        Some(faraday_keys::CopyCheck::AnotherSeed(_)) => Scanned::AnotherSeed,
        None => Scanned::NotSeedQr,
    }
}
