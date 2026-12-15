//! What a key's page says of its backup (`docs/BACKUP-FLOW.md` §8, `main`'s `BackupFlowArea::row`
//! and `waits`): how many of the places the plan gives a key made here are written. A key no flow
//! made here (unlocked from a stick) has none, and signs at once.

use crate::flow::BackupFlow;
use crate::kind::Kind;

/// How far the backup of a key made in a flow is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyBackup {
    /// The sticks written.
    pub written: usize,
    /// The sticks the plan gives it.
    pub places: usize,
    /// Every place is written: the key no longer waits.
    pub all: bool,
}

impl BackupFlow {
    /// The backup of the key of `kind` known by `subject` (its GPG fingerprint or Secure Boot
    /// owner GUID), among this flow and those beside it, where a flow made it.
    #[must_use]
    pub fn key_backup(&self, kind: Kind, subject: &[u8]) -> Option<KeyBackup> {
        core::iter::once(self)
            .chain(self.beside.iter())
            .find(|f| {
                f.kind == kind
                    && f.made
                    && f.subject
                        .as_ref()
                        .is_some_and(|s| crate::make::names(s.id.as_str(), subject))
            })
            .map(|f| {
                let (written, places) = f.written_of();
                KeyBackup {
                    written,
                    places,
                    all: f.all_written(),
                }
            })
    }
}
