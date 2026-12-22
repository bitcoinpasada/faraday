//! What a vault file needs of the memory a computer has free at each step of an open that takes
//! memory in proportion to the file (`main`'s `vault/area.rs:3731-3840`, F206 point 4), and the
//! limits the open is held to, for Unlock and for a KeePass export's check.

use faraday_keys::job::{Budget, Parsed};

use crate::vault_machines::{APP_MIB, unlock_need_mib};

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
        Need::Unlock { memory_mib, len } => unlock_need_mib(memory_mib, len),
        Need::Inflate { plain } => mib(times(2, plain)).saturating_add(APP_MIB),
        Need::Parse {
            document,
            attachments,
        } => mib(times(OPEN_DOCUMENT_TIMES, document)
            .saturating_add(times(OPEN_ATTACHMENT_TIMES, attachments)))
        .saturating_add(APP_MIB),
    }
}

/// What an open may take of the memory `free` MiB this computer has free (`docs/VAULT.md` §2):
/// the room the document's structures have, and the checks of a compressed file's plaintext and of
/// the document before its parse, each against [`need_mib`]. The owner that opens the file hands
/// them to its job (A35).
pub fn limits(free: u32) -> (usize, Budget, Parsed) {
    const MIB: usize = 1024 * 1024;
    // What is free beside the app: `free` was read after the copy the job holds was made.
    let room = (free as usize)
        .saturating_mul(MIB)
        .saturating_sub(APP_MIB as usize * MIB);
    let budget: Budget = Box::new(move |plain| {
        let need = need_mib(Need::Inflate { plain });
        if need > free { Err(need) } else { Ok(()) }
    });
    // What the parse check counted is also the most the open takes, however much is free.
    let parsed: Parsed = Box::new(move |document, attachments| {
        let need = need_mib(Need::Parse {
            document,
            attachments,
        });
        if need > free {
            Err(need)
        } else {
            Ok(Some(
                (need.saturating_sub(APP_MIB) as usize).saturating_mul(MIB),
            ))
        }
    });
    (room, budget, parsed)
}
