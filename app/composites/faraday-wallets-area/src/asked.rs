//! What a child asked of the device that waits for an answer: which child, so the answer goes to
//! it and to no other (03 A7: the composite reads nothing in a child's state).

use faraday_kernel::{AtLock, Gate, Public, ScanFor, plain_at_lock};

/// A child that can ask for a reveal or a scan.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Asker {
    /// The Wallets feature.
    Wallets,
    /// The Create feature.
    Create,
    /// The Restore feature.
    Restore,
    /// The seeds feature.
    Seeds,
    /// The core import feature.
    CoreImport,
    /// The Check an address flow, which asks for a scan.
    Check,
    /// Explore, whose eyes ask for a reveal.
    Explore,
    /// The silent payments feature.
    Silent,
    /// The backup feature.
    Backup,
    /// The backup flow, which asks for a reveal of what it backs up.
    BackupFlow,
    /// The spend backup feature.
    SpendBackup,
}

/// A child's ask, on its way up with the child that made it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Ask for the device check that gates a reveal, for this child.
    Reveal(Asker, Gate),
    /// Ask the camera for a scan for this child.
    Scan(Asker, ScanFor),
}

/// The reveal and the scan in flight. A lock and a page left wipe both, so an answer that comes
/// after is dropped.
/// A reveal ask in flight: the child and the gate it waits on.
#[derive(Clone, Copy)]
struct Pending {
    who: Asker,
    gate: Gate,
}

/// A scan ask in flight: the child and what it asked for, which names the slot of a key scanned
/// for one.
#[derive(Clone, Copy)]
struct Scanning {
    who: Asker,
    scan: ScanFor,
}

#[derive(Default, AtLock)]
pub(crate) struct Asked {
    #[lock(session)]
    reveal: Option<Pending>,
    #[lock(session)]
    scan: Option<Scanning>,
}

impl Asked {
    /// Whether the scan in flight is Spend from a backup's.
    pub(crate) fn spend_scans(&self) -> bool {
        self.scan.is_some_and(|s| s.who == Asker::SpendBackup)
    }

    /// Whether the scan in flight is a key slot's of Make a new wallet.
    pub(crate) fn slot_scans(&self) -> bool {
        self.scan.is_some_and(|s| s.who == Asker::Create)
    }

    /// The slot (from 0) of Make a new wallet whose scan is answered, once.
    pub(crate) fn slot_scanned(&mut self) -> Option<u8> {
        match self.scanned_for() {
            Some((Asker::Create, ScanFor::SlotKey(n @ 1..))) => Some(n - 1),
            _ => None,
        }
    }

    /// Remember a reveal ask. One slot, as `main` had: the newest ask replaces the open one, so
    /// the older gate's answer clears nothing.
    pub(crate) fn ask_reveal(&mut self, who: Asker, gate: Gate) {
        self.reveal = Some(Pending { who, gate });
    }

    /// Remember a scan ask, on the same terms.
    pub(crate) fn ask_scan(&mut self, who: Asker, scan: ScanFor) {
        self.scan = Some(Scanning { who, scan });
    }

    /// The child whose reveal this gate answers, once; none for any other gate.
    pub(crate) fn cleared(&mut self, gate: Gate) -> Option<Asker> {
        match self.reveal {
            Some(Pending { who, gate: asked }) if asked == gate => {
                self.reveal = None;
                Some(who)
            }
            _ => None,
        }
    }

    /// The child whose scan this text answers, once.
    pub(crate) fn scanned(&mut self) -> Option<Asker> {
        self.scanned_for().map(|(who, _)| who)
    }

    /// As [`Asked::scanned`], with what the child asked for.
    pub(crate) fn scanned_for(&mut self) -> Option<(Asker, ScanFor)> {
        self.scan.take().map(|s| (s.who, s.scan))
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
plain_at_lock!(Asker, Pending, Scanning);
