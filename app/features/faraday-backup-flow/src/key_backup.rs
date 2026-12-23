//! What a key's page says of its backup (`docs/BACKUP-FLOW.md` §8, `main`'s `BackupFlowArea::row`
//! and `waits`): how many of the places the plan gives a key made here are written. A key no flow
//! made here (unlocked from a stick) has none, and signs at once.

use faraday_kernel::feature::KeyMark;
use faraday_kernel::shared::Backups;
use faraday_kernel::vaults::GpgBackup;
use faraday_kernel::{FileId, View};
use faraday_text::Text;

use crate::flow::BackupFlow;
use crate::kind::Kind;
use crate::vaults_step::vault_files;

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
    /// subject that is no fingerprint is left out, and so is a key restored, which waits for none.
    #[must_use]
    pub fn gpg_backups(&self) -> Vec<GpgBackup> {
        core::iter::once(self)
            .chain(self.beside.iter())
            .filter(|f| f.kind == Kind::Gpg && f.made && f.restore.is_none())
            .filter_map(|f| {
                let fingerprint = bytes(f.subject.as_ref()?.id.as_str())?;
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

    /// Whether this flow made the key of `kind` known by `subject`.
    pub(crate) fn is_key(&self, kind: Kind, subject: &[u8]) -> bool {
        self.kind == kind
            && self.made
            && self
                .subject
                .as_ref()
                .is_some_and(|s| crate::make::names(s.id.as_str(), subject))
    }

    /// The key this flow made or restored, by what its page is found by; none for a wallet.
    pub(crate) fn key_mark(&self) -> Option<KeyMark> {
        let id = self.subject.as_ref()?.id.as_str();
        match self.kind {
            Kind::Gpg => bytes(id).map(KeyMark::Gpg),
            Kind::SecureBoot => bytes(id).map(KeyMark::SecureBoot),
            Kind::Wallet => None,
        }
    }

    /// The file of Files the Done card's **Unlock {vault}** opens for plan vault `v`, with the
    /// name it shows: an open vault's own, else the file with the very bytes the sticks were
    /// written with, never one told by its name alone.
    pub(crate) fn done_file(&self, v: usize, view: &View<'_>) -> Option<(FileId, Text)> {
        if let Some(id) = self.open_id(v) {
            return Some((view.vaults.source_of(id)?, view.vaults.name_of(id)?.clone()));
        }
        let sha = self.sealed_of(v)?.sha;
        vault_files(view)
            .into_iter()
            .find(|(file, _)| view.vaults.file_sha(*file) == Some(sha))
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

/// The `N` bytes of a public value in hex.
fn bytes<const N: usize>(hex: &str) -> Option<[u8; N]> {
    let mut out = [0u8; N];
    if hex.len() != 2 * N {
        return None;
    }
    for (b, pair) in out.iter_mut().zip(hex.as_bytes().chunks_exact(2)) {
        *b = u8::from_str_radix(core::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}
