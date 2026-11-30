//! Why an unlock did not go on, as the page words it (`main`'s `unlock_error`).

use faraday_vault::file::Error;

/// A key file refused, by what `UnlockParts::read` found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFault {
    Empty,
    Database,
    Damaged,
}

/// Why the last unlock stopped. Public facts only: no passphrase, no key file's bytes.
#[derive(Clone, Debug)]
pub enum Problem {
    /// A stick is in the way, or the self-test has not passed (`may_load_keys`).
    RemoveFirst,
    /// The passphrase is empty.
    TypeThePassphrase,
    /// The vault file is no longer in Files.
    VaultGone,
    /// The key file chosen is no longer in Files: its name.
    KeyGone(faraday_text::Text),
    /// The key file chosen is refused: why, and its name.
    KeyFile(KeyFault, faraday_text::Text),
    /// This computer has not the memory free: what it needs and what it has, MiB.
    Memory { need: u32, free: u32 },
    /// This computer does not say what it has free, and the vault is over Light: its memory, MiB.
    MemoryUnknown { memory: u32 },
    /// The same vault is open already: its name and the file it was opened from.
    AlreadyOpen {
        label: faraday_text::Text,
        file: faraday_text::Text,
    },
    /// The passphrase, or the key file with it, is wrong: whether a key file was tried.
    Wrong { key_file: bool },
    /// The open stopped: the vault crate's reason, and what the computer had free, MiB.
    Stopped(Error, Option<u32>),
}
