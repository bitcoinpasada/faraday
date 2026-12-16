//! The vaults the lock before this build sealed, and one sealed by itself since, read back for a later stick write
//! (`docs/BACKUP-FLOW.md` §15.8): each file's name and SHA-256, never a record or a key.

use faraday_kernel::vaults::SealedCopy;
use faraday_keys::vault::VaultId;
use faraday_vault_seal::{How, Outcome};

use crate::State;

/// A lookup. Each vault the last lock sealed, in the order the lock met them: the Outbox file it
/// was written under, the SHA-256 of that file, and the vault a remembered summary names as
/// keeping that copy. A vault the lock closed, kept or lost is not one.
pub(crate) fn sealed_at_lock(state: &State) -> Vec<SealedCopy> {
    let last = &state.seal.last().0;
    last.iter().filter_map(|o| copy(state, o)).collect()
}

/// A lookup. The same of vault `id`, sealed by itself since the last lock.
pub(crate) fn sealed_now(state: &State, id: VaultId) -> Option<SealedCopy> {
    let mut made = state.seal.outcomes().iter().rev();
    made.find(|o| o.id == Some(id)).and_then(|o| copy(state, o))
}

/// What `o` wrote, where it sealed its vault.
fn copy(state: &State, o: &Outcome) -> Option<SealedCopy> {
    match o.how {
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
    }
}
