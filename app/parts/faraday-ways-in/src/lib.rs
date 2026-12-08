//! An application part: the ways in to a key (Scan, From Files, Type) and the key-form pick.
//! Section 09 §4.3: `State` (fields private), `Msg`, `Press`, `update`, a `Read<'s>` view for its
//! owner's `present`, and `AtLock` for `State`.
//!
//! Each opener (Add a key, My seed makes my wallet, Check a signer, Spend's sign card, Restore's
//! slot, Check's backup menu, Convert's source, Check a multisig setup's Setup card) names which key forms it takes and which it shows
//! first; the rest are under Other forms. The part holds the form being typed and the word grid
//! under it.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod opener;
mod slot;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_forms::Form;

pub use opener::{
    ADD_A_KEY, CHECK_A_SIGNER, CHECK_BACKUP, CONVERT_FROM, MULTISIG_SETUP, Opener, Opening,
    RESTORE_SLOT, SEED_MAKES_WALLET, SPEND_SIGN, Way,
};
pub use slot::{KeyAt, Refusal as SlotRefusal, SlotKey, Wants};
pub use state::State;
pub use update::{Msg, Press, update};

/// The read view the owner's `present` maps to a kit model.
pub struct Read<'s> {
    state: &'s State,
}

impl<'s> Read<'s> {
    /// The view of `state`.
    #[must_use]
    pub fn of(state: &'s State) -> Read<'s> {
        Read { state }
    }

    /// The form being typed.
    #[must_use]
    pub fn form(&self) -> Form {
        self.state.form()
    }

    /// The chips of the other forms are shown.
    #[must_use]
    pub fn other_forms(&self) -> bool {
        self.state.other_forms()
    }

    /// The word grid's view.
    #[must_use]
    pub fn grid(&self) -> faraday_word_grid::Read<'s> {
        faraday_word_grid::Read::of(self.state.grid())
    }
}
