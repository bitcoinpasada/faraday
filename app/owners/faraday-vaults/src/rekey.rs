//! Change passphrase and Memory, made where the store is (`docs/VAULT.md` §8, `main`'s
//! `vault_set_passphrase` and `vault_memory_step`).
//!
//! A new passphrase is the vault's next seal's, and the vault is sealed alone at once and closed
//! (`lock_one`): sealed, its Unlock opens on the file the Outbox took, holding the key file it was
//! sealed with, for the one unlock with the new passphrase (F301). A seal that cannot be made
//! (no randomness yet, the contents too large, memory short) leaves the vault open with the
//! change counted, says why, and the next seal writes it; the file it was opened from is not
//! touched either way, so a failure leaves the vault as it was on disk. A memory step is refused
//! where this computer could not unlock with it (Unlock's own test), else it is the next seal's.

use faraday_kernel::{Ctx, Effects, Feature};
use faraday_keys::vault::VaultId;
use faraday_vault_contents::{Rekey, Rekeyed};

use crate::{Msg, Out, State, Vaults};

/// The contents page's Change passphrase or Memory step.
pub(crate) fn asked(
    state: &mut State,
    id: VaultId,
    rekey: Rekey,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    match rekey {
        Rekey::Passphrase(phrase) => {
            let open = state.open.each().iter().any(|o| o.id == id);
            if !open
                || state.seal.sealing()
                || state.rekeying.is_some()
                || !state.open.store.set_passphrase(id, phrase)
            {
                return told(state, id, Rekeyed::Locked, cx);
            }
            // An item moved out of it and not sealed in its target yet is in no file once this
            // vault is written: it stays open with the change counted, and the seal that writes it
            // comes after the target's (`main`'s `vault_lock_one`).
            if let Some(target) = state.open.lock_first(id) {
                return crate::update::put_told(state, Some(id), cx)
                    .note(faraday_vault_contents::Said::LockFirst(target));
            }
            // A made key whose `.keyx` was deleted is taken back first: no seal writes it, and
            // Unlock does not hold it.
            crate::update::take_back_lost_keys(state, cx);
            // The key file the vault is sealed with is held for its one unlock.
            state.open.store.hold_sealed_parts(id);
            state.rekeying = Some(id);
            match crate::update::lock_one(state, id, cx) {
                Some(fx) => fx.and(settle(state, cx)),
                None => {
                    state.rekeying = None;
                    state.open.store.clear_made_parts();
                    Effects::none()
                }
            }
        }
        Rekey::Step(kib, free) => {
            let len = state.open.store.facts(id).map(|f| f.len);
            let Some(len) = len.filter(|_| !state.seal.sealing()) else {
                return told(state, id, Rekeyed::Locked, cx);
            };
            if let Some(why) = faraday_vault_unlock::step_refusal(free, kib / 1024, len) {
                return told(state, id, Rekeyed::Memory(why), cx);
            }
            let done = match state.open.store.set_step(id, kib) {
                Some(moved) => Rekeyed::Stepped(moved),
                None => Rekeyed::Locked,
            };
            // A step taken is a change of the vault: the watchers hear of it, as of an edit.
            let fx = if matches!(done, Rekeyed::Stepped(true)) {
                crate::update::put_told(state, Some(id), cx)
            } else {
                Effects::none()
            };
            fx.and(told(state, id, done, cx))
        }
    }
}

/// The page told what came of its ask.
fn told(state: &mut State, id: VaultId, done: Rekeyed, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    Vaults::update(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Rekeyed(id, done)),
        cx,
    )
}

/// After every message of the seal: the seal of a new passphrase that ended opens the vault's
/// Unlock on the file written, or says why it was not written.
pub(crate) fn settle(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_vault_seal::How;
    let Some(id) = state.rekeying.filter(|_| !state.seal.sealing()) else {
        return Effects::none();
    };
    state.rekeying = None;
    let ended = state
        .seal
        .outcomes()
        .iter()
        .rev()
        .find(|o| o.id == Some(id))
        .map(|o| (o.how, o.name.clone()));
    let parts = state.open.store.take_made_parts();
    match ended {
        Some((How::Sealed { .. }, name)) => {
            let Some(file) = state.seal.take_written(id) else {
                return Effects::none();
            };
            let name = cx
                .view
                .session
                .outbox()
                .iter()
                .find(|f| f.id == file)
                .map_or(name, |f| f.name.clone());
            let open = faraday_vault_unlock::Open {
                file,
                name,
                made: true,
                parts,
                waits: false,
            };
            Vaults::update(
                state,
                Msg::Unlock(faraday_vault_unlock::Msg::Open(open)),
                cx,
            )
        }
        // The vault stays open with the change counted: the next seal writes it.
        Some((How::Kept(why), name)) => {
            Effects::none().note(faraday_vault_seal::Stopped { name, why })
        }
        Some((How::Closed | How::Lost(_), _)) | None => Effects::none(),
    }
}
