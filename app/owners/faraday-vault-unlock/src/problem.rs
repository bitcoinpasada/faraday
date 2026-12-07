//! Why an unlock did not go on, as the page words it (`main`'s `unlock_error`).

use faraday_kernel::Public;
use faraday_kernel::feature::{UnlockAnswer, UnlockWhy};
use faraday_vault::file::Error;
use faraday_vault::kdbx::keyfile::KeyFileError;

/// Why the last unlock stopped. Public facts only: no passphrase, no key file's bytes.
#[derive(Public)]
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
    KeyFile(KeyFileError, faraday_text::Text),
    /// This computer has not the memory free: what it needs and what it has, MiB.
    Memory {
        /// The memory the vault needs, in MiB.
        need: u32,
        /// The memory the computer has free, in MiB.
        free: u32,
    },
    /// This computer does not say what it has free, and the vault is over Light: its memory, MiB.
    MemoryUnknown {
        /// The computer's memory, in MiB.
        memory: u32,
    },
    /// The same vault is open already: its name and the file it was opened from.
    AlreadyOpen {
        /// The name of the vault that is open.
        label: faraday_text::Text,
        /// The file it was opened from.
        file: faraday_text::Text,
    },
    /// The passphrase, or the key file with it, is wrong: whether a key file was tried.
    Wrong {
        /// Whether a key file was given.
        key_file: bool,
    },
    /// The open stopped: the vault crate's reason, and what the computer had free, MiB.
    Stopped(Error, Option<u32>),
}

impl Problem {
    /// What the import is told of a try that ended with the vault locked, as a fact: the import's
    /// page words it.
    pub(crate) fn answer(&self) -> UnlockAnswer {
        let why = match self {
            Problem::Wrong { .. } => return UnlockAnswer::Wrong,
            Problem::RemoveFirst => UnlockWhy::RemoveFirst,
            Problem::TypeThePassphrase => UnlockWhy::TypeThePassphrase,
            Problem::VaultGone => UnlockWhy::VaultGone,
            Problem::KeyGone(name) => UnlockWhy::KeyGone(name.clone()),
            Problem::KeyFile(fault, name) => UnlockWhy::KeyFile(*fault, name.clone()),
            Problem::Memory { need, free } => UnlockWhy::Memory {
                need: *need,
                free: *free,
            },
            Problem::MemoryUnknown { memory } => UnlockWhy::MemoryUnknown {
                memory: *memory,
                light: crate::need::LIGHT_MIB,
            },
            Problem::AlreadyOpen { label, file } => UnlockWhy::AlreadyOpen {
                label: label.clone(),
                file: file.clone(),
            },
            Problem::Stopped(e, free) => UnlockWhy::Stopped(e.clone(), *free),
        };
        UnlockAnswer::Refused(why)
    }
}
