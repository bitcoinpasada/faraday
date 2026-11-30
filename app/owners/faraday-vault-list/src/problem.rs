//! What Create says is wrong, as data: the wording is `present`'s (03 §10).

use faraday_vault::kdbx::keyfile::KeyFileError;

/// Why Create does not go on. Each is shown as the form's error line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A stick is attached: it comes out first.
    RemoveFirst,
    /// Step `n` (from 1) is not answered yet.
    FinishStep(usize),
    /// A passphrase is empty.
    EveryPassphrase,
    /// A passphrase is not typed the same twice.
    EachPassphrase,
    /// The key file chosen is no longer in Files.
    KeyGone,
    /// The key file chosen is refused: why (its name is the form's).
    KeyFile(KeyFileError),
    /// This computer cannot allocate the cost.
    ChooseACost,
    /// This computer does not say what it has free, and the cost is over Light's.
    MemoryUnknown,
    /// The session's randomness has not arrived.
    NoRandomness,
    /// The memory is not one the file writes.
    CostNotWritten,
    /// A key file made for the vault could not be put in Files.
    KeyNotKept,
    /// The file could not be made or put in Files.
    NotMade,
}
