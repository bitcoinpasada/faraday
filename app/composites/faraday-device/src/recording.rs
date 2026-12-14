//! The set a secret offered on the Secret out sheet is part of: its public facts wait here until
//! the sheet says the files are written, and are then recorded on their key. A sheet closed any
//! other way, or a lock, drops them. They are no secret and no share or part.

use faraday_kernel::session::RecordSet;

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

faraday_kernel::reset_at_lock!(Recording => Recording::Nothing);
