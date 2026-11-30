//! The vault composite's reads and changes (03 §7.2, §7.3).

use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_text::Text;
use faraday_vault::Record;

use super::change;
use crate::cx::Edits;
use crate::message::Public;

/// The vault area's pages, the vault composite's and its children's (06 §4.2). The kernel's, so
/// that the online app's `Nav` names them without an edge to an owner (09 §4.5).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    Vaults,
    CreateVault,
    Unlock,
    Contents,
    Codes,
}

pub trait Read {
    /// Each open vault, its records and their marks.
    fn open(&self) -> &OpenVaults;
    /// The vault a save goes to.
    fn current(&self) -> Option<VaultId>;
    /// Counts every change to what the vaults hold; a memo's key.
    fn edits(&self) -> Edits;
    /// Each open vault a sealing Lock cannot seal, as read when the vault last changed or the
    /// lock last stopped: the Lock sheet names it and offers Lock without sealing (05 §7.2).
    fn lock_blocks(&self) -> &[LockBlock] {
        &[]
    }
    /// How many of the session's random answers the seals of the changed vaults take, for the
    /// Lock sheet to say whether the pool holds them (`main`'s `seal_answers_needed`).
    fn seal_answers(&self) -> usize {
        0
    }
}

/// An open vault a sealing Lock names: its changes would be lost (it is past the ceiling, or
/// cannot be written as it is), or its last seal ran out of memory (`short`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockBlock {
    /// The file the vault was opened from.
    pub name: Text,
    /// The bytes its changes are over the most a vault holds; `None` where the vault cannot be
    /// written as it is.
    pub over: Option<usize>,
    /// The memory in MiB the vault's last seal needed, where it ran out: the vault is not lost
    /// and Lock tries again (`main`'s `Stuck::Short`). Kept until the vault changes.
    pub short: Option<u32>,
    /// The file of the vault an item moved out of this one is waiting in: this vault's last
    /// sealed file still holds the item, and is let go with that vault, so that a lock that
    /// lets it go unsealed lets this one go (`main`'s `vault_lock_moved`).
    pub moved: Option<Text>,
}

impl LockBlock {
    /// Whether a sealing Lock would lose this vault's changes (`main`'s `loses`), as against a
    /// vault short of memory only.
    #[must_use]
    pub fn loses(&self) -> bool {
        self.short.is_none() && self.moved.is_none()
    }
}

/// A record into an open vault, from a feature outside the vault area (`None`: the current one).
pub struct Put {
    pub vault: Option<VaultId>,
    pub record: Record,
}

/// The only change no feature gives: only the runtime gives it, at a lock (05 §7.2).
pub struct Close {
    pub seal: bool,
    /// The lock is the idle timer's: no one is there to ask, so a vault that cannot be sealed is
    /// let go (`main`'s `idle_locked_after`).
    pub idle: bool,
}

pub enum Change {
    Put(Put),
    Close(Close),
}

/// Why a `Put` went nowhere: the vault owner's own, since `faraday_keys::Refusal` words what a key
/// or a wallet is refused and has no case for either (03 §7.3).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum PutRefusal {
    /// The vault asked for is not open, or none is open and none was named.
    NoVault,
    /// The vault has no room for the record: the file would pass its ceiling, or be unwritable.
    NoRoom,
}

/// How a `Close` ended.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Closed {
    /// Every open vault was met: the lock goes on.
    All,
    /// A vault could not be sealed in a lock that does not let changes go: it stays open with
    /// them, the vaults after it stay open, and the lock stops (05 §7.2 step 3).
    Stopped,
}

pub enum Done {
    Put(Result<(), PutRefusal>),
    Close(Closed),
}

pub enum Changed {
    Opened(VaultId),
    Closed(VaultId),
    /// A record was put in or taken out.
    Edited(VaultId),
}

change!(Vaults, Put => Result<(), PutRefusal>, Err(PutRefusal::NoVault));
change!(Vaults, Close => Closed, Closed::All);
