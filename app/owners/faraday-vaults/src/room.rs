//! What this computer has free, told to the store (`docs/VAULT.md` §2, `main`'s `tell_copy_room`):
//! a count that copies a vault's document is made only where the copy fits. The port answers with
//! a message, so what is free is read as a vault opens, after each change of an open one, and
//! again once a count found it short; a seal reads it itself as it starts.

use faraday_kernel::vaults::copy_room_of;
use faraday_kernel::{Effects, Public};
use faraday_keys::vault::VaultId;
use faraday_port::ask::Memory;

use crate::{Msg, Out, State};

/// What was free, and the vaults as they were when it was asked.
#[derive(Default, Public)]
pub(crate) struct Told {
    free: Option<u32>,
    of: Vec<(VaultId, u64)>,
}

impl Told {
    /// The MiB free the store last went by, where the computer says.
    pub(crate) fn free(&self) -> Option<u32> {
        self.free
    }
}

/// Asks what is free where an open vault changed since it was last asked, or a count was not made
/// for want of memory.
pub(crate) fn ask(state: &mut State) -> Effects<Msg, Out> {
    let store = &state.open.store;
    let held = state.open.held.as_ref().map(|h| h.vault.id);
    let ids = state.open.each().iter().map(|o| o.id).chain(held);
    let now: Vec<(VaultId, u64)> = ids.map(|id| (id, store.version(id))).collect();
    let short = store.take_copy_short();
    let changed = now != state.told.of;
    state.told.of = now;
    if state.told.of.is_empty() || !(changed || short) {
        return Effects::none();
    }
    Effects::none().ask(Memory, (), |(), free| Msg::Free(free))
}

/// `free` MiB is free now: the store is told, and what the Lock sheet says of the vaults is read
/// again where the figure moved, for a count that could not be made (`main`'s
/// `forget_short_reads`).
pub(crate) fn told(state: &mut State, free: Option<u32>) {
    state.open.store.set_copy_room(free.map(copy_room_of));
    if state.told.free != free {
        state.told.free = free;
        state.open.forget_short_read();
    }
}
