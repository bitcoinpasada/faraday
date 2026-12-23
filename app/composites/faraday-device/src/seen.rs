//! The sticks the person has visited, as a lock carries them: the stick that is still in after a
//! lock is the one seen before it, so the Files badge's dot does not stand for it again
//! (`docs/DESIGN.md` §4.8: the dot stands while a stick "has not been visited since it arrived",
//! and a lock does not make it arrive again).

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::storage::StickId;

/// The sticks visited, kept across a lock (any mode).
pub const SEEN: CarryName = CarryName::new("device.sticks-seen", false, true);

/// The most sticks carried.
const MOST: usize = 64;

/// The sticks visited.
#[derive(Public, CarryValue, PartialEq, Eq)]
pub struct Seen(Vec<StickId>);

impl Seen {
    /// The sticks to carry.
    pub fn of(ids: &[StickId]) -> Seen {
        Seen(ids.iter().take(MOST).cloned().collect())
    }

    /// The sticks as they were carried.
    pub fn ids(self) -> Vec<StickId> {
        self.0
    }
}
