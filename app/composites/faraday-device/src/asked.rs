//! Which area asked for the device check or for a scan, so the answer goes back to that area and
//! to no other (03 A7).

use faraday_kernel::{AtLock, Gate, Holds, Public, ScanFor};

/// The areas that ask.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Area {
    Keys,
    Wallets,
}

/// What an area asks.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Ask {
    Reveal(Gate),
    Scan(ScanFor),
}

/// The reveal and the scan in flight. A lock and a page left wipe both.
#[derive(Default)]
pub(crate) struct Waiting {
    reveal: Option<Area>,
    scan: Option<Area>,
}

impl Waiting {
    pub(crate) fn ask_reveal(&mut self, who: Area) {
        self.reveal = Some(who);
    }

    pub(crate) fn ask_scan(&mut self, who: Area) {
        self.scan = Some(who);
    }

    /// The area whose reveal this answers, once.
    pub(crate) fn cleared(&mut self) -> Option<Area> {
        self.reveal.take()
    }

    /// The area whose scan this text answers, once.
    pub(crate) fn scanned(&mut self) -> Option<Area> {
        self.scan.take()
    }

    /// The area whose reveal waits no more, once.
    pub(crate) fn dropped(&mut self) -> Option<Area> {
        self.reveal.take()
    }

    pub(crate) fn left(&mut self) {
        self.reveal = None;
        self.scan = None;
    }
}

impl AtLock for Waiting {
    fn holds(&self) -> Holds {
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.left();
    }
}
