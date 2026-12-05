//! What a child asked of the device that waits for an answer: which child, so the answer goes to
//! it and to no other (03 A7: the composite reads nothing in a child's state).

use faraday_kernel::{AtLock, Gate, Public, ScanFor, plain_at_lock};

/// A child that can ask for a scan.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Asker {
    /// The calculators feature, as the one that asked.
    Calculators,
    /// The invoice feature, as the one that asked.
    Invoice,
    /// The ots check feature, as the one that asked.
    OtsCheck,
}

/// A child's ask, on its way up with the child that made it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Lightning's reveal of the node's private key, under its gate.
    Reveal(Gate),
    /// A scan asked by a feature.
    Scan(Asker, ScanFor),
}

/// The reveal and the scan in flight. A lock and a page left wipe both, so an answer that comes
/// after is dropped.
/// A reveal ask in flight: the gate it waits on.
#[derive(Clone, Copy, PartialEq)]
struct Pending(Gate);

#[derive(Default, AtLock)]
pub(crate) struct Asked {
    #[lock(session)]
    reveal: Option<Pending>,
    #[lock(session)]
    scan: Option<Asker>,
}

impl Asked {
    /// Remember a reveal ask. One slot: the newest ask replaces the open one, so the older gate's
    /// answer clears nothing.
    pub(crate) fn ask_reveal(&mut self, gate: Gate) {
        self.reveal = Some(Pending(gate));
    }

    /// Remember a scan ask, on the same terms.
    pub(crate) fn ask_scan(&mut self, who: Asker) {
        self.scan = Some(who);
    }

    /// Whether this gate is the one asked under, once; no other gate is.
    pub(crate) fn cleared(&mut self, gate: Gate) -> bool {
        if self.reveal == Some(Pending(gate)) {
            self.reveal = None;
            true
        } else {
            false
        }
    }

    /// The child whose scan this text answers, once.
    pub(crate) fn scanned(&mut self) -> Option<Asker> {
        self.scan.take()
    }

    /// The Devices sheet was put away without an answer: the reveal waits no more.
    pub(crate) fn dropped(&mut self) {
        self.reveal = None;
    }

    /// The page was left: nothing waits.
    pub(crate) fn left(&mut self) {
        self.reveal = None;
        self.scan = None;
    }
}

// A child's name and a gate hold no secret; the `Option` that holds them drops them at a lock.
plain_at_lock!(Asker, Pending);
