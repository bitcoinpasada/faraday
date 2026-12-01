//! The read view the owner's `present` maps to a kit model.

use crate::state::State;

/// What the owner's `present` reads of the making: borrowed, never copied.
pub struct Read<'s>(&'s State);

impl State {
    /// The read view.
    pub fn read(&self) -> Read<'_> {
        Read(self)
    }
}

impl<'s> Read<'s> {
    /// The making whole, for the accessors it offers.
    pub fn state(&self) -> &'s State {
        self.0
    }
}
