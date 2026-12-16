//! What a key's page says of its backup (`docs/BACKUP-FLOW.md` §8, `main`'s `BackupFlowArea::row`
//! and `waits`): how many of the places the plan gives a key made here are written. A key no flow
//! made here (unlocked from a stick) has none, and signs at once.

use faraday_kernel::shared::Backups;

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
    /// Whether this flow made the key of `kind` known by `subject`.
    pub(crate) fn is_key(&self, kind: Kind, subject: &[u8]) -> bool {
        self.kind == kind
            && self.made
            && self
                .subject
                .as_ref()
                .is_some_and(|s| crate::make::names(s.id.as_str(), subject))
    }

    /// The wallet this flow made, to the screens that cannot read it (`Facts::backups`), while its
    /// sticks are not all written.
    pub(crate) fn say_backup(&self, into: &mut Backups) {
        if let (Kind::Wallet, Some(s)) = (self.kind, &self.subject)
            && self.made
            && self.waiting()
        {
            into.add_unwritten(&s.id);
        }
    }

    /// The backup of the key of `kind` known by `subject` (its GPG fingerprint or Secure Boot
    /// owner GUID), among this flow and those beside it, where a flow made it.
    #[must_use]
    pub fn key_backup(&self, kind: Kind, subject: &[u8]) -> Option<KeyBackup> {
        core::iter::once(self)
            .chain(self.beside.iter())
            .find(|f| f.is_key(kind, subject))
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
