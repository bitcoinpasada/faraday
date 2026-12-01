//! What a child asked of the device that waits for an answer: which child, so the answer goes to
//! it and to no other (03 A7: the composite reads nothing in a child's state).

use faraday_kernel::{AtLock, Gate, Holds, Public, ScanFor};

/// A child that can ask for a reveal or a scan.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Asker {
    Wallets,
    Create,
    Restore,
    Seeds,
    CoreImport,
    Addresses,
    Silent,
    Backup,
    BackupFlow,
    SpendBackup,
}

/// A child's ask, on its way up with the child that made it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Ask {
    Reveal(Asker, Gate),
    Scan(Asker, ScanFor),
}

/// The reveal and the scan in flight. A lock and a page left wipe both, so an answer that comes
/// after is dropped.
#[derive(Default)]
pub(crate) struct Asked {
    reveal: Option<(Asker, Gate)>,
    scan: Option<Asker>,
}

impl Asked {
    /// Remember a reveal ask. Refused while another child's waits; the same child asking again
    /// replaces its own, since the Devices sheet's Cancel gives no answer.
    pub(crate) fn ask_reveal(&mut self, who: Asker, gate: Gate) -> bool {
        if self.reveal.is_some_and(|(open, _)| open != who) {
            return false;
        }
        self.reveal = Some((who, gate));
        true
    }

    /// Remember a scan ask, on the same terms.
    pub(crate) fn ask_scan(&mut self, who: Asker) -> bool {
        if self.scan.is_some_and(|open| open != who) {
            return false;
        }
        self.scan = Some(who);
        true
    }

    /// The child whose reveal this gate answers, once; none for any other gate.
    pub(crate) fn cleared(&mut self, gate: Gate) -> Option<Asker> {
        match self.reveal {
            Some((who, asked)) if asked == gate => {
                self.reveal = None;
                Some(who)
            }
            _ => None,
        }
    }

    /// The child whose scan this text answers, once.
    pub(crate) fn scanned(&mut self) -> Option<Asker> {
        self.scan.take()
    }

    /// The page was left: nothing waits.
    pub(crate) fn left(&mut self) {
        self.reveal = None;
        self.scan = None;
    }
}

impl AtLock for Asked {
    fn holds(&self) -> Holds {
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.left();
    }
}
