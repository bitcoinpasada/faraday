use faraday_kernel::AtLock;

use crate::area::Area;

/// What this power-on saw of each wallet's backup. It holds no secret: fingerprints, master ids,
/// file hashes and names only, so a lock wipes nothing here; the records are carried across it and
/// the RAM-only marks and held checks are not (the feature's `carry`).
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    area: Area,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            area: Area::default(),
        }
    }

    /// The list's area state.
    pub fn area(&self) -> &Area {
        &self.area
    }

    /// The list's area state, to change.
    pub fn area_mut(&mut self) -> &mut Area {
        &mut self.area
    }
}
