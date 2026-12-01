//! The signed amounts the vault owner keeps beside the open vaults (03 §7.7, rules A40 and A41):
//! read when a vault opens or the setting turns on, noted into, let go when a vault closes and
//! written into every writable vault at a sealing Close or a vault's own Lock. Only this module
//! changes an `Amounts`. The vaults a seal would write into are counted as changed with the nonce
//! history's (`history::marks`).

use faraday_crypto::work::Compute;
use faraday_keys::vault::VaultId;
use faraday_vault_seal::amounts;

use crate::{State, history};

fn read_all(state: &mut State) {
    let ids: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    for id in ids {
        read_one(state, id);
    }
}

fn read_one(state: &mut State, id: VaultId) {
    let entries = amounts::read(&state.open.store, id);
    state.amounts.read_vault(id, &entries);
}

/// The setting as the view states it, against the value last read: turned on, every open vault is
/// read again; turned off, what was read and what waits stay, unused.
pub(crate) fn follow_setting(state: &mut State, on: bool) {
    if state.amounts.set_on(on) && on {
        read_all(state);
    }
    history::marks(state);
}

/// A vault was kept open: with the setting on its signed-amount records are read (the setting is
/// read first, so a vault opened after a lock follows it).
pub(crate) fn opened(state: &mut State, on: bool, id: VaultId) {
    if state.amounts.set_on(on) && on {
        read_all(state);
    } else if on {
        read_one(state, id);
    }
    history::marks(state);
}

/// The store lost vaults: what was read from them goes; what waits stays until a lock.
pub(crate) fn closed(state: &mut State) {
    let open: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    state.amounts.keep_open(&open);
    history::marks(state);
}

/// `tx` signed with `amounts` noted: whether it was new.
pub(crate) fn note(state: &mut State, tx: [u8; 32], amounts: &[u64]) -> bool {
    let added = state.amounts.note(tx, amounts);
    if added {
        history::marks(state);
    }
    added
}

/// Whether a seal would write something of what waits into open vault `id`.
pub(crate) fn lacks(state: &State, id: VaultId) -> bool {
    state.amounts.is_on()
        && !state.amounts.pending().is_empty()
        && amounts::lacks(&state.open.store, id, state.amounts.pending())
}

/// Costs what `amounts::write` costs for each open vault: a sealing Close writes what waits into
/// every writable open vault before it builds the seal targets.
pub(crate) fn seal(state: &mut State, c: &Compute) {
    let ids: Vec<VaultId> = state.open.each().iter().map(|o| o.id).collect();
    write_into(state, c, &ids);
}

/// The same for one vault, before the vault card's Lock seals it alone.
pub(crate) fn seal_one(state: &mut State, c: &Compute, id: VaultId) {
    write_into(state, c, &[id]);
}

fn write_into(state: &mut State, c: &Compute, ids: &[VaultId]) {
    if !state.amounts.is_on() || state.amounts.pending().is_empty() {
        return;
    }
    for &id in ids {
        if amounts::write(&mut state.open.store, c, id, state.amounts.pending()) {
            state.open.edited(id);
        }
    }
    history::marks(state);
}
