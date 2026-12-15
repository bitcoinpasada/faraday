//! The vaults the lock before this build sealed, read back for a later stick write
//! (`docs/BACKUP-FLOW.md` §15.8): each file's name and SHA-256, never a record or a key.

use faraday_kernel::vaults::SealedCopy;
use faraday_vault_seal::How;

use crate::State;

/// A lookup. Each vault the last lock sealed, in the order the lock met them: the Outbox file it
/// was written under, the SHA-256 of that file, and the vault a remembered summary names as
/// keeping that copy. A vault the lock closed, kept or lost is not one.
pub(crate) fn sealed_at_lock(state: &State) -> Vec<SealedCopy> {
    state
        .seal
        .last()
        .0
        .iter()
        .filter_map(|o| match o.how {
            How::Sealed { digest, .. } => Some(SealedCopy {
                name: o.name.clone(),
                sha: digest,
                vault: state
                    .summaries
                    .all()
                    .iter()
                    .find(|s| s.copies.contains(&digest))
                    .map(|s| s.id),
            }),
            How::Closed | How::Lost(_) | How::Kept(_) => None,
        })
        .collect()
}
