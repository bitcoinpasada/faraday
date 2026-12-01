//! The nonce history the vault owner keeps beside the open vaults (03 §7.5, rules A37 and A38):
//! read when a vault opens or the setting turns on, noted into, let go when a vault closes and
//! written into every writable vault at a sealing Close. Only this module changes a `Nonces`.

use faraday_crypto::work::Compute;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, NonceEntry};
use faraday_kernel::{Effects, Top};
use faraday_keys::vault::VaultId;
use faraday_vault_seal::nonces;

use crate::{Msg, State, signed};

/// `Changed::Nonces`, where the history's generation moved since `before`.
pub(crate) fn told(state: &State, before: u64) -> Effects<Msg, Top> {
    if state.nonces.generation() == before {
        return Effects::none();
    }
    Effects::none().out(Top::Shared(Changed::Vaults(vaults::Changed::Nonces)))
}

/// Costs a walk of one vault's records for each vault. The history reads every open vault again,
/// in place of what it held.
fn read_all(state: &mut State) {
    let ids: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    for id in ids {
        read_one(state, id);
    }
}

fn read_one(state: &mut State, id: VaultId) {
    let (entries, unreadable) = nonces::read(&state.open.store, id);
    state.nonces.read_vault(id, &entries, unreadable);
}

/// The setting as the view states it, against the value the history last read: turned on, every
/// open vault is read again; turned off, what was read and what waits both stay (only compared and written no more).
pub(crate) fn follow_setting(state: &mut State, on: bool) {
    if state.nonces.set_on(on) && on {
        read_all(state);
    }
    marks(state);
}

/// A vault was kept open: with the setting on its nonce records are read (the setting is read
/// first, so a vault opened after a lock follows it).
pub(crate) fn opened(state: &mut State, on: bool, id: VaultId) {
    if state.nonces.set_on(on) && on {
        read_all(state);
    } else if on {
        read_one(state, id);
    }
    marks(state);
}

/// The store lost vaults: what was read from them goes, and with none open what waits goes too.
pub(crate) fn closed(state: &mut State) {
    let open: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    state.nonces.keep_open(&open);
    marks(state);
}

/// Entries of `tx` noted: whether any was new.
pub(crate) fn note(state: &mut State, tx: [u8; 32], entries: &[NonceEntry]) -> bool {
    let added = state.nonces.note(tx, entries);
    if added {
        marks(state);
    }
    added
}

/// Costs a walk of each open vault's nonce and signed-amount records, where something waits. The
/// vaults a seal would write something of what waits into are counted as changed (`seal_answers`,
/// `lock_blocks` and the Lock sheet agree with what the seal writes).
pub(crate) fn marks(state: &mut State) {
    let nonces = state.nonces.is_on() && !state.nonces.pending().is_empty();
    let found: Vec<VaultId> = state
        .open
        .each()
        .iter()
        .map(|o| o.id)
        .filter(|&id| {
            (nonces && nonces::lacks(&state.open.store, id, state.nonces.pending()))
                || signed::lacks(state, id)
        })
        .collect();
    state.open.set_nonce_marks(found);
}

/// Costs what `nonces::write` costs for each open vault. A sealing Close writes what waits into
/// every writable open vault before it builds the seal targets; a vault that gained a record is
/// counted changed.
pub(crate) fn seal(state: &mut State, c: &Compute) {
    let ids: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    write_into(state, c, &ids);
}

/// The same for one vault, before the vault card's Lock seals it alone (`main` wrote at every
/// seal, so a vault locked alone loses nothing noted).
pub(crate) fn seal_one(state: &mut State, c: &Compute, id: VaultId) {
    write_into(state, c, &[id]);
}

fn write_into(state: &mut State, c: &Compute, ids: &[VaultId]) {
    if !state.nonces.is_on() || state.nonces.pending().is_empty() {
        return;
    }
    for &id in ids {
        if nonces::write(&mut state.open.store, c, id, state.nonces.pending()) {
            state.open.edited(id);
        }
    }
    marks(state);
}
