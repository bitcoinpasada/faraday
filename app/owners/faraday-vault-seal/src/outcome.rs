//! What a lock did with each open vault, kept for the next scope (05 §7.4, "vault summaries"):
//! public facts only (a name, a count, a digest), never a record or a key.

use faraday_kernel::vaults::KnownRecord;
use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_keys::vault::VaultId;
use faraday_text::Text;

/// What is carried across a lock: one entry for every vault the lock met.
pub const SEALED: CarryName = CarryName::new("vault-seal.sealed", false, false);

/// Why a vault was not sealed. Each word is `main`'s: the seal's own refusals, kept as facts.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
pub enum Why {
    /// A Lock without saving: the changes were let go on purpose.
    Declined,
    /// The session's randomness had not arrived: nothing is drawn from a missing seed.
    NoSeed,
    /// The store gave no job: the vault cannot be written as it is.
    CannotWrite,
    /// The contents are past the ceiling, by this many bytes.
    Full(usize),
    /// The seal needs this many MiB the computer could not give.
    Memory(u32),
    /// The seal failed for another reason, or its file went nowhere.
    Failed,
}

/// What became of one open vault at a lock.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
#[carry(check = sound)]
pub enum How {
    /// Written into the Outbox: the seal count it now has and the SHA-256 of the file. An idle
    /// lock that could not allocate the vault's new memory step sealed again at the file's own
    /// cost: `step_dropped`, the changes kept and the step not.
    Sealed {
        /// The number of vaults sealed.
        count: u64,
        /// The digest of what was written.
        digest: [u8; 32],
        /// Whether the step that came before was dropped.
        step_dropped: bool,
    },
    /// Nothing to write (unchanged, or read-only): closed as it is.
    Closed,
    /// Changes the lock did not write, and why. The vault was let go.
    Lost(Why),
    /// Changes the seal did not write, and why. The vault stays open (a lock of one vault).
    Kept(Why),
}

impl How {
    /// A seal count is at least 1 (`main`'s `summaries.rs`): one of 0 is no record of a seal.
    fn sound(self) -> Option<How> {
        (!matches!(self, How::Sealed { count: 0, .. })).then_some(self)
    }
}

/// One vault's outcome, by the name of its file.
#[derive(Public, CarryValue, PartialEq, Eq)]
pub struct Outcome {
    /// The open vault it was, while the lock that made it runs; not carried (a handle means
    /// nothing to the next build).
    #[carry(skip)]
    pub id: Option<VaultId>,
    /// The vault's name.
    pub name: Text,
    /// How it ended.
    pub how: How,
    /// What the file written holds; `None` where none was written, or its contents were not read.
    pub kept: Option<Kept>,
}

/// What a sealed file holds, read from the records it was sealed from: public facts only.
#[derive(Public, CarryValue, PartialEq, Eq)]
pub struct Kept {
    /// The vault it is a copy of: the root group's UUID in hex.
    pub vault: [u8; 32],
    /// What it holds (`faraday_kernel::vaults::vault_holds`), which a backup asks whether
    /// everything its plan puts in the vault is there, with what was known of each secret then.
    pub holds: Vec<KnownRecord>,
}

/// The outcomes of one lock, in the order the vaults were met.
#[derive(Public, CarryValue, Default, PartialEq, Eq)]
pub struct Outcomes(pub Vec<Outcome>);

impl Outcomes {
    /// Whether the lock lost changes.
    pub fn lost(&self) -> bool {
        self.0.iter().any(|o| matches!(o.how, How::Lost(_)))
    }
}
