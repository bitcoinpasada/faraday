//! What a vault file needs of the memory a computer has free at each step that takes memory in
//! proportion to the file (`main`'s `vault/area.rs:3731-3840`, F206 point 4). The one function the
//! check before an unlock and the open's own limits ask.

/// What the app itself takes beside a vault's unlock memory and file, MiB.
pub const APP_MIB: u32 = faraday_present::vault_machines::APP_MIB;

/// Light's memory, MiB: the unlock that opens anywhere, and the most a computer that does not say
/// what it has free unlocks.
pub const LIGHT_MIB: u32 = faraday_present::vault_machines::LIGHT_MIB;

/// How many times the document an open holds at its peak, the file and the body beside it
/// included: 15.7 on a vault of entries. An attachment takes twice its length.
const OPEN_DOCUMENT_TIMES: u64 = 16;
/// How many times the attachments an open holds at its peak.
const OPEN_ATTACHMENT_TIMES: u64 = 2;

/// The steps of an unlock that take memory.
#[derive(Clone, Copy, Debug)]
pub enum Need {
    /// Unlocking a file.
    Unlock {
        /// The Argon2id memory, MiB.
        memory_mib: u32,
        /// The file's length in bytes.
        len: usize,
    },
    /// Inflating a compressed body once it is decrypted: the buffer and the file beside it.
    Inflate {
        /// The plaintext length the body states, in bytes.
        plain: usize,
    },
    /// Parsing the XML document of an inflated body: the document and the attachments beside it.
    Parse {
        /// The XML document's length, in bytes.
        document: usize,
        /// The attachments' length together, in bytes.
        attachments: usize,
    },
}

/// The memory a computer needs free for `step`, MiB.
pub fn need_mib(step: Need) -> u32 {
    const MIB: u64 = 1024 * 1024;
    let mib = |bytes: u64| u32::try_from(bytes.div_ceil(MIB)).unwrap_or(u32::MAX);
    let times = |n: u64, len: usize| n.saturating_mul(len as u64);
    match step {
        // Twice the file to the nearest MiB, as a figure a person was shown.
        Need::Unlock { memory_mib, len } => {
            faraday_present::vault_machines::unlock_need_mib(memory_mib, len)
        }
        Need::Inflate { plain } => mib(times(2, plain)).saturating_add(APP_MIB),
        Need::Parse {
            document,
            attachments,
        } => mib(times(OPEN_DOCUMENT_TIMES, document)
            .saturating_add(times(OPEN_ATTACHMENT_TIMES, attachments)))
        .saturating_add(APP_MIB),
    }
}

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
