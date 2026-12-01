//! The dice entry's place on Create (`main`'s `vault/dice.rs`). The entry itself, its pad, its
//! word list, its rolls and the roller, is the randomness feature's (`faraday-randomness`'s
//! `DiceEntry`, which holds the rolls as a secret and hands back the words as `Out::Used`);
//! Create holds only which passphrase the entry was opened for.

/// Which passphrase the dice entry is open for.
#[derive(Default)]
pub struct Dice {
    open: Option<usize>,
}

impl Dice {
    /// Opens the entry for passphrase `i`.
    pub(crate) fn start(&mut self, i: usize) {
        self.open = Some(i);
    }

    /// Whether the entry is open.
    pub(crate) fn holds(&self) -> bool {
        self.open.is_some()
    }

    /// Closes the entry.
    pub(crate) fn close(&mut self) {
        self.open = None;
    }
}
