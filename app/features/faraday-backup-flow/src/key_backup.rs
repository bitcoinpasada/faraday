//! What a key's page says of its backup (`docs/BACKUP-FLOW.md` §8, `main`'s `BackupFlowArea::row`
//! and `waits`): how many of the places the plan gives a key made here are written. A key no flow
//! made here (unlocked from a stick) has none, and signs at once.

use faraday_kernel::vaults::GpgBackup;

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
    /// Each GPG key a flow here made, by its fingerprint, with how far its backup is written. A
    /// subject that is no fingerprint is left out.
    #[must_use]
    pub fn gpg_backups(&self) -> Vec<GpgBackup> {
        core::iter::once(self)
            .chain(self.beside.iter())
            .filter(|f| f.kind == Kind::Gpg && f.made)
            .filter_map(|f| {
                let fingerprint = fingerprint(f.subject.as_ref()?.id.as_str())?;
                let (written, places) = f.written_of();
                Some(GpgBackup {
                    fingerprint,
                    written,
                    places,
                    all: f.all_written(),
                })
            })
            .collect()
    }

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

/// The 20 bytes of a fingerprint in hex.
fn fingerprint(hex: &str) -> Option<[u8; 20]> {
    let mut out = [0u8; 20];
    if hex.len() != 40 {
        return None;
    }
    for (b, pair) in out.iter_mut().zip(hex.as_bytes().chunks_exact(2)) {
        *b = u8::from_str_radix(core::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}
