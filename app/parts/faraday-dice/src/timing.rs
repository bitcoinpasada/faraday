//! The roller's timings and limits (they were the kit's `ROLLER_*` tokens; the logic reads
//! them, and a part names no kit crate).

/// How long the die tumbles after a click, ms (Material's short 4).
pub(crate) const ROLLER_ONE_TUMBLE_MS: u64 = 200;
/// How long a tumbling die shows one face before the next, ms.
pub(crate) const ROLLER_FACE_MS: u64 = 90;
/// The longest number of rolls a typed number may name.
pub(crate) const ROLLER_COUNT_MAX: u32 = 9_999;
/// The most digits a typed number has.
pub(crate) const ROLLER_COUNT_DIGITS: usize = 4;
