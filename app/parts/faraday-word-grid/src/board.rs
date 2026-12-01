//! Which keyboard a list is typed on (`main`'s `word_entry::keyboard_for`).

use faraday_bip::bip39::{Language, Script};

/// The keyboard a wordlist is typed on. The two Chinese lists are looked up by a Mandarin reading
/// rather than spelled, so they have keyboards of their own: pinyin for Simplified, 注音 for
/// Traditional. The feature maps this to the kit's keyboard kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    /// Letters: the six lists written in Latin letters, typed as their ASCII fold.
    Latin,
    /// Kana, for Japanese.
    Kana,
    /// Jamo, for Korean.
    Jamo,
    /// Pinyin readings, for Chinese (Simplified).
    Pinyin,
    /// 注音 readings, for Chinese (Traditional).
    Zhuyin,
}

impl Board {
    /// The keyboard `lang` is typed on.
    #[must_use]
    pub fn of(lang: Language) -> Board {
        match lang.script() {
            Script::Latin => Board::Latin,
            Script::Kana => Board::Kana,
            Script::Jamo => Board::Jamo,
            Script::Pinyin => Board::Pinyin,
            Script::Zhuyin => Board::Zhuyin,
        }
    }

    /// Whether a list is looked up by its reading rather than spelled.
    #[must_use]
    pub fn reads(self) -> bool {
        matches!(self, Board::Pinyin | Board::Zhuyin)
    }
}
