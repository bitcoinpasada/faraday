use faraday_kernel::AtLock;

use crate::area::Area;
use crate::reads::Read;

/// What this power-on saw of each wallet's backup. It holds no secret: fingerprints, master ids,
/// file hashes and names only, so a lock wipes nothing here; the records are carried across it and
/// the RAM-only marks and held checks are not (the feature's `carry`).
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    area: Area,
    /// What the open vaults keep of each wallet's backup, as last read; a lock closes them.
    #[lock(public)]
    reads: Vec<Read>,
}

impl State {
    /// What the open vaults keep of each wallet's backup was read again.
    pub fn set_reads(&mut self, reads: Vec<Read>) {
        self.reads = reads;
    }

    /// The wallets as last read: the loaded ones and those of the open vaults.
    pub(crate) fn reads(&self) -> &[Read] {
        &self.reads
    }

    /// What was read of the wallet with this id.
    pub(crate) fn read(&self, id: &str) -> Option<&Read> {
        self.reads.iter().find(|r| r.id == id)
    }

    pub(crate) fn new() -> State {
        State {
            area: Area::default(),
            reads: Vec::new(),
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
