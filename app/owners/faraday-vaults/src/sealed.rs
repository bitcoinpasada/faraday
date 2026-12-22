//! The vaults the lock before this build sealed, and one sealed by itself since, read back for a later stick write
//! (`docs/BACKUP-FLOW.md` §15.8): each file's name and SHA-256 and the tokens of what it holds, never a record or a key.

use faraday_kernel::vaults::SealedCopy;
use faraday_keys::vault::VaultId;
use faraday_vault_seal::{How, Outcome};

use crate::State;

/// A lookup. Each vault the last lock sealed, in the order the lock met them: the Outbox file it
/// was written under, the SHA-256 of that file, the vault it is a copy of and what it holds. A vault the
/// lock closed, kept or lost is not one.
pub(crate) fn sealed_at_lock(state: &State) -> Vec<SealedCopy> {
    let last = &state.seal.last().0;
    last.iter().filter_map(copy).collect()
}

/// A lookup. The same of vault `id`, sealed by itself since the last lock.
pub(crate) fn sealed_now(state: &State, id: VaultId) -> Option<SealedCopy> {
    let mut made = state.seal.outcomes().iter().rev();
    made.find(|o| o.id == Some(id)).and_then(copy)
}

/// What `o` wrote, where it sealed its vault.
fn copy(o: &Outcome) -> Option<SealedCopy> {
    match o.how {
        How::Sealed { digest, .. } => Some(SealedCopy {
            name: o.name.clone(),
            sha: digest,
            vault: o.kept.as_ref().map(|k| k.vault),
            holds: o.kept.as_ref().map(|k| k.holds.clone()),
        }),
        How::Closed | How::Lost(_) | How::Kept(_) => None,
    }
}
