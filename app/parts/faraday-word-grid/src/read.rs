//! What the owner's `present` reads of the words.

use faraday_bip::bip39::Language;

use crate::board::Board;
use crate::entry::WordEntry;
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
        self.state.boxes(self.state.filled())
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

    /// The on-screen keyboard's shift is on.
    #[must_use]
    pub fn shift(&self) -> bool {
        self.state.shift()
    }

    /// The list of lists is open.
    #[must_use]
    pub fn languages(&self) -> bool {
        self.state.languages()
    }

    /// Nothing is typed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.state.is_empty()
    }
}
