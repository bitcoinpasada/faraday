//! What a lock that stopped at a vault says: the vault by its file's name and why it could not be
//! sealed (`main`'s `stopped_text`, `vault/errors.rs:27`).

use faraday_kernel::{Line, Public, Show, Worded};
use faraday_text::Text;

use crate::outcome::Why;

/// The note a lock puts up when it stops: the vault stays open with its changes.
#[derive(Public, PartialEq, Eq)]
pub struct Stopped {
    pub name: Text,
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
            Why::Memory(mib) => Line::Filled(Text::fill(
                s.vault_error_memory,
                &[&Text::num(u64::from(mib))],
            )),
            Why::Failed | Why::Declined => Line::Fixed(s.vault_error_unwritable),
        }
    }
}
