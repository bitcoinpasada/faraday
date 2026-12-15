//! What a new vault costs to open and which machines it opens on: the presets, the sizes, the
//! machines and the estimates (`main`'s `vault/area.rs:3622-3720`, `3845-3853`).

use faraday_vault::file;

/// The presets (`docs/VAULT.md` §3.1): memory in MiB and passes, in order of memory. A name is
/// the screen's, by place.
pub const PRESETS: [(u32, u32); 5] = [(64, 3), (128, 3), (256, 3), (512, 3), (1024, file::PASSES)];

/// The place after the presets that stands for a custom cost.
pub const CUSTOM: usize = PRESETS.len();

/// A custom cost's memory choices, MiB: the file's steps, each written as stated.
pub const CUSTOM_MEMORY: [u32; 5] = [64, 128, 256, 512, 1024];

/// A custom cost's memory when the form starts: used only while the preset is `CUSTOM`.
pub const CUSTOM_START_MIB: u32 = 512;

/// Light's memory, MiB: the cost that opens anywhere, and the most a computer that does not say
/// what it has free makes.
pub const LIGHT_MIB: u32 = faraday_present::vault_machines::LIGHT_MIB;

/// The sizes Create offers, in order of memory: the preset each takes and the machines it is for
/// besides this one, in `MACHINES` order. The label is the screen's, by place.
pub const SIZES: [(usize, [bool; 5]); 4] = [
    (0, [true, false, false, false, true]),
    (1, [true, false, false, false, true]),
    (2, [true, false, false, true, false]),
    (3, [true, false, false, false, false]),
];

/// The size a new vault starts on: Light, which opens on every machine.
pub const DEFAULT_SIZE: usize = 0;

pub(crate) use faraday_present::vault_machines::{MACHINE_MIB, Weakest, here_limit};

/// Estimated seconds to unlock 64 MiB at 3 passes on each machine, in `MACHINE_MIB`'s order. The
/// recent PC (first) is also this computer's figure.
const MACHINE_SECONDS: [f64; 5] = [0.2, 0.3, 0.8, 2.2, 3.2];

/// Estimated seconds to unlock `memory_mib` at `passes` on machine `k`.
pub fn machine_seconds(k: usize, memory_mib: u32, passes: u32) -> f64 {
    MACHINE_SECONDS[k] * f64::from(memory_mib) / 64.0 * f64::from(passes) / 3.0
}

/// The length of a new vault's file: one step of plaintext.
pub fn new_file_len() -> usize {
    file::file_len(file::STEP)
}

/// The memory a computer needs free to unlock a file of `len` bytes at `memory_mib`, MiB: the
/// unlock memory, twice the file to the nearest MiB, and the app.
pub fn need_mib(memory_mib: u32, len: usize) -> u32 {
    faraday_present::vault_machines::unlock_need_mib(memory_mib, len)
}

/// The place of the largest preset whose memory is at most `limit` MiB.
pub fn strongest_within(limit: u32) -> usize {
    (0..PRESETS.len())
        .rev()
        .find(|&k| PRESETS[k].0 <= limit)
        .unwrap_or(0)
}

/// The machine that gives a vault the least unlock memory among those chosen, and its MiB: this
/// computer what it has free (`here`), any other half of its memory. `not_here` drops this
/// computer; with none chosen it is this computer.
pub fn weakest_of(here: u32, not_here: bool, on: &[bool; 5]) -> (Weakest, u32) {
    faraday_present::vault_machines::weakest_of(
        here,
        faraday_present::vault_machines::Ticks { not_here, on: *on },
    )
}

/// The bits an unlock cost adds to every passphrase (`docs/VAULT.md` §3.1): one guess is memory
/// times passes of Argon2id's 1 KiB block steps, and the cost adds the base-2 logarithm of that
/// count. An estimate: it counts work.
pub fn cost_bits(memory_mib: u32, passes: u32) -> f32 {
    (f64::from(memory_mib) * 1024.0 * f64::from(passes)).log2() as f32
}
