//! The signed amounts the vault owner keeps beside the open vaults (03 §7.7, rules A40 and A41):
//! read when a vault opens, noted into, carried across a lock, let go when a vault closes and
//! written into every writable vault at a sealing Close or a vault's own Lock. Only this module
//! changes an `Amounts`. The vaults a seal would write into are counted as changed with the nonce
//! history's (`history::marks`).

use faraday_crypto::work::Compute;
use faraday_kernel::Carried;
use faraday_kernel::vaults::Amounts;
use faraday_keys::vault::VaultId;
use faraday_vault_seal::amounts::{self, WAITING, Waiting};

use crate::{State, history};

fn read_one(state: &mut State, id: VaultId) {
    let entries = amounts::read(&state.open.store, id);
    state.amounts.read_vault(id, &entries);
}

/// The setting as the view states it: it decides only what a seal writes, so what is read and what
/// waits are compared whatever it says.
pub(crate) fn follow_setting(state: &mut State, on: bool) {
    state.amounts.set_on(on);
    history::marks(state);
}

/// A vault was kept open: its signed-amount records are read, whatever the setting (which is read
/// first, so a vault opened after a lock follows it).
pub(crate) fn opened(state: &mut State, on: bool, id: VaultId) {
    state.amounts.set_on(on);
    read_one(state, id);
    history::marks(state);
}

/// A build starts with the setting as the view states it and what waited at the lock before.
pub(crate) fn start(carried: &mut Carried, on: bool) -> Amounts {
    let mut amounts = Amounts::default();
    amounts.set_on(on);
    if let Some(Waiting(waiting)) = carried.take::<Waiting>(WAITING) {
        amounts.restore(waiting);
    }
    amounts
}

/// What waits for a seal goes across the lock (05 §7.4); what each vault held is the vault's.
pub(crate) fn carry(state: &State, into: &mut Carried) {
    if !state.amounts.pending().is_empty() {
        into.put(WAITING, &Waiting(state.amounts.pending().to_vec()));
    }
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

/// Whether a seal would write something of what waits into open vault `id` (the setting on).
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
