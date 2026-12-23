//! What the owner's `present` reads of the words.

use faraday_bip::bip39::Language;

use crate::board::Board;
use crate::entry::{Live, WordEntry};
use crate::state::State;

/// The read view the owner's `present` maps to a kit model: the words are a secret and are read
/// only to be drawn masked, taken whole by an Add, or counted.
pub struct Read<'s> {
    state: &'s State,
}

impl<'s> Read<'s> {
    /// The view of `state`.
    #[must_use]
    pub fn of(state: &'s State) -> Read<'s> {
        Read { state }
    }

    /// The list the words are typed from.
    #[must_use]
    pub fn language(&self) -> Language {
        self.state.language()
    }

    /// Its place in the table of lists.
    #[must_use]
    pub fn language_at(&self) -> u8 {
        self.state.language_at()
    }

    /// The keyboard the list is typed on.
    #[must_use]
    pub fn board(&self) -> Board {
        Board::of(self.state.language())
    }

    /// How many boxes the grid shows.
    #[must_use]
    pub fn boxes(&self) -> usize {
        // A word open for an edit and those held after it stand in their boxes too.
        // So does the empty box of one emptied on a Latin list.
        let aside = self.keys().map_or_else(
            || self.state.emptied(),
            |w| w.held_indices().count() + usize::from(w.is_open()),
        );
        self.state.boxes(self.state.filled() + aside)
    }

    /// The word counts offered, each a chip.
    #[must_use]
    pub fn counts(&self) -> &'static [u8] {
        self.state.counts()
    }

    /// The count chosen.
    #[must_use]
    pub fn chosen(&self) -> usize {
        self.state.chosen()
    }

    /// How many words are in.
    #[must_use]
    pub fn filled(&self) -> usize {
        self.state.filled()
    }

    /// The entry of a list with a keyboard of its own.
    #[must_use]
    pub fn keys(&self) -> Option<&'s WordEntry> {
        self.state.keys()
    }

    /// The words typed as text, for a Latin list.
    #[must_use]
    pub fn typed(&self) -> &'s str {
        self.state.typed()
    }

    /// The words the one being typed can become, as they are offered: the place of each is what a
    /// press on it sends ([`crate::Msg::Pick`]).
    #[must_use]
    pub fn candidates(&self) -> Vec<u16> {
        self.state.candidates()
    }

    /// Whether a word is drawn as bullets once it is taken.
    #[must_use]
    pub fn masked(&self) -> bool {
        self.state.masked
    }

    /// The caret in the keys of the word being typed on a list's own keyboard; `None` at their
    /// end.
    #[must_use]
    pub fn keyed_at(&self) -> Option<usize> {
        self.state.keyed_at
    }

    /// The caret of a Latin list's text, in characters; `None` at the end.
    #[must_use]
    pub fn at(&self) -> Option<usize> {
        self.state.at()
    }

    /// The keys that lead to a word now, as characters, for the owner's keyboard to dim the rest:
    /// the entry's own on a list with a keyboard of its own; on a Latin list the next letter of
    /// every word the one being typed can become (every letter where none is begun, none past a
    /// whole word, every letter while the caret is inside the text).
    #[must_use]
    pub fn live(&self) -> Live {
        if let Some(keys) = self.state.keys() {
            return *keys.live();
        }
        if self.state.at().is_some() {
            return Live::from_chars('a'..='z');
        }
        Live::from_chars(crate::words::live_letters(
            self.state.language(),
            self.state.typed(),
        ))
    }

    /// Nothing is typed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.state.is_empty()
    }
}
