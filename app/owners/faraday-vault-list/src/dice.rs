//! The dice entry's place on Create (`main`'s `vault/dice.rs`). The entry itself, its pad, its
//! word list and the roller, is the randomness feature's; Create holds what the entry gives it:
//! the rolls a passphrase is being made of, a secret while the form is open.

use faraday_text::secret::SecretText;

/// The rolls typed so far for the passphrase being made, and which passphrase it is.
#[derive(Default)]
pub struct Dice {
    open: Option<usize>,
    rolls: SecretText,
}

impl Dice {
    /// Opens the entry for passphrase `i`.
    pub(crate) fn start(&mut self, i: usize) {
        self.rolls.clear();
        self.open = Some(i);
    }

    /// Whether rolls are held.
    pub(crate) fn holds(&self) -> bool {
        self.open.is_some() || !self.rolls.as_str().is_empty()
    }

    /// Closes the entry: the rolls are wiped.
    pub(crate) fn close(&mut self) {
        self.rolls.clear();
        self.open = None;
    }
}
