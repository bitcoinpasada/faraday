//! What a lock that stopped at a vault says: the vault by its file's name and why it could not be
//! sealed (`main`'s `stopped_text`, `vault/errors.rs:27`).

use faraday_kernel::{Line, Public, Show, Worded};
use faraday_text::Text;

use crate::outcome::Why;

/// The note a lock puts up when it stops: the vault stays open with its changes.
#[derive(Public, PartialEq, Eq)]
pub struct Stopped {
    /// The vault's name.
    pub name: Text,
    /// Why the seal stopped.
    pub why: Why,
}

impl Worded for Stopped {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        let name = &self.name;
        match self.why {
            Why::Full(over) => Line::Filled(Text::fill(
                s.vault_cannot_seal,
                &[name.as_str(), &Text::num(over as u64)],
            )),
            Why::CannotWrite => Line::Filled(Text::fill(s.vault_lock_unwritable, &[name.as_str()])),
            Why::NoSeed => Line::Fixed(s.no_randomness),
            // The vault is named with what it needs (`main`'s `vault_lock_short`).
            Why::Memory(mib) => {
                let need = Text::fill(s.vault_error_memory, &[&Text::num(u64::from(mib))]);
                Line::Filled(Text::fill(
                    s.vault_lock_short,
                    &[name.as_str(), need.as_str()],
                ))
            }
            Why::Failed | Why::Declined => Line::Fixed(s.vault_error_unwritable),
        }
    }
}
