//! The rollers' timings and limits (they were the kit's `ROLLER_*` tokens; the logic reads
//! them, and a part names no kit crate).

/// The five-dice roller: how long its dice tumble before their values land, ms.
pub(crate) const ROLLER_TUMBLE_MS: u64 = 700;
/// The one-die roller: how long the die tumbles after a click, ms (Material's short 4).
pub(crate) const ROLLER_ONE_TUMBLE_MS: u64 = 200;
/// The five-dice roller: the pause after its values land before the next tumble, ms.
pub(crate) const ROLLER_PAUSE_MS: u64 = 350;
/// How long a tumbling die shows one face before the next, ms.
pub(crate) const ROLLER_FACE_MS: u64 = 90;
/// The longest number of rolls a typed number may name.
pub(crate) const ROLLER_COUNT_MAX: u32 = 9_999;
/// The most digits a typed number has.
pub(crate) const ROLLER_COUNT_DIGITS: usize = 4;
/// The five-dice roller: the most faces that land in one tick under Reduce motion, so that a
/// click rolled to the end is never one long frame.
pub(crate) const ROLLER_FIVE_BATCH: usize = 400;
