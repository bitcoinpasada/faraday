//! Why a computer does not unlock a vault, by the memory it has free: the check before an unlock.
//! What each step of an open needs, and the open held to it, is `faraday_present::vault_open`.

use faraday_present::vault_open::{Need, need_mib};

/// Light's memory, MiB: the unlock that opens anywhere, and the most a computer that does not say
/// what it has free unlocks.
pub const LIGHT_MIB: u32 = faraday_present::vault_machines::LIGHT_MIB;

/// Why this computer does not unlock a vault of `memory_mib` unlock memory and a file of `len`
/// bytes, by what it has free: `None` when it does. Not knowing what it has free, it unlocks only
/// Light's, which opens anywhere (`docs/VAULT.md` §3.1).
pub fn refusal(free: Option<u32>, memory_mib: u32, len: usize) -> Option<crate::problem::Problem> {
    let need = need_mib(Need::Unlock { memory_mib, len });
    match free {
        Some(free) if need > free => Some(crate::problem::Problem::Memory { need, free }),
        None if memory_mib > LIGHT_MIB => {
            Some(crate::problem::Problem::MemoryUnknown { memory: memory_mib })
        }
        _ => None,
    }
}

/// Why this computer, with `free` MiB free (`None` where it does not say), would not unlock a vault
/// of `memory_mib` unlock memory and a file of `len` bytes, as the unlock tells it: what Memory on
/// an open vault refuses a step for, so that no vault is sealed at a step this computer could not
/// open again. `None` when it would.
pub fn step_refusal(
    free: Option<u32>,
    memory_mib: u32,
    len: usize,
) -> Option<faraday_kernel::feature::UnlockWhy> {
    match refusal(free, memory_mib, len)?.answer() {
        faraday_kernel::feature::UnlockAnswer::Refused(why) => Some(why),
        _ => None,
    }
}
