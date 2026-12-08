//! The set a secret offered on the Secret out sheet is part of: its public facts wait here until
//! the sheet says the files are written, and are then recorded on their key. A sheet closed any
//! other way, or a lock, drops them. They are no secret and no share or part.

use faraday_kernel::session::RecordSet;
use faraday_kernel::{AtLock, Holds};

/// The facts waiting for the files to be written.
pub(crate) enum Recording {
    /// The secret on the sheet is no whole set, or no sheet is up.
    Nothing,
    /// The set the secret on the sheet belongs to.
    Set(RecordSet),
}

impl Recording {
    /// The facts waiting, once.
    pub(crate) fn take(&mut self) -> Option<RecordSet> {
        match core::mem::replace(self, Recording::Nothing) {
            Recording::Nothing => None,
            Recording::Set(made) => Some(made),
        }
    }
}

impl AtLock for Recording {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Recording::Nothing;
    }
}
