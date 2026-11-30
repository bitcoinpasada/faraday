//! What the Lock sheet and a stopped lock read of the vault and session owners: whether a sealing
//! Lock would lose a vault's changes, and whether the seals wait for randomness (`main`'s
//! `lock_would_lose_seen` and `seal_waits`). Read from the owners' caches; nothing is worked out
//! here.

use faraday_kernel::View;
use faraday_kernel::session::ANSWER_POOL;

/// Whether the session's random answers do not hold what the seals of the changed vaults draw:
/// the seed has not arrived, or fewer answers wait than the seals take (`main`'s `seal_waits`).
/// The need is capped at the pool's size: the pool refills as the seals draw, so a lock of more
/// vaults than it holds is no reason to wait for ever (`main`'s `answers_ready`).
pub(crate) fn seal_waits(view: &View<'_>) -> bool {
    let need = view.vaults.seal_answers();
    need > 0 && (!view.session.seeded() || view.session.answers() < need.min(ANSWER_POOL))
}

/// Whether a sealing Lock would lose a vault's changes, so the Lock sheet offers Lock without
/// sealing: a vault is past the ceiling or cannot be written, or the seals wait for randomness
/// (`main`'s `lock_would_lose_seen`). A vault only short of memory loses nothing: Lock tries
/// again.
pub(crate) fn lock_loses(view: &View<'_>) -> bool {
    view.vaults.lock_blocks().iter().any(|b| b.loses()) || seal_waits(view)
}

/// Whether a vault is named for the memory its last seal ran short of (`main`'s `blocks.short`).
pub(crate) fn lock_short(view: &View<'_>) -> bool {
    view.vaults.lock_blocks().iter().any(|b| b.short.is_some())
}
