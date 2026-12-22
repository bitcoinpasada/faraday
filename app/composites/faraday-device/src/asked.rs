//! Which area asked for the device check or for a scan, so the answer goes back to that area and
//! to no other (03 A7).

use faraday_kernel::{AtLock, Gate, Public, ScanFor, Ticket, WalletId, plain_at_lock};

/// The areas that ask.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Area {
    /// The keys area.
    Keys,
    /// The wallets area.
    Wallets,
    /// The signing area.
    Signing,
    /// The checks area.
    Checks,
    /// The tools area.
    Tools,
    /// The files area.
    Files,
    /// Home's Scan: what it reads goes where its kind goes (`docs/SCANNING.md` §4.2).
    Home,
    /// The key scanner of a loaded wallet a spend is short of a key for: what it reads goes where
    /// its kind goes (`docs/SCANNING.md` §4.3).
    WalletKey(WalletId),
    /// A key's details' Scan my copy, by the key's fingerprint: the SeedQR it reads is compared
    /// with that key's words and never loaded.
    KeyCopy([u8; 4]),
    /// Restore a GPG key's Scan the public key: the key it reads is filed and its restore opens.
    GpgPublic,
    /// The vault owner, which asked the camera for a paperkey's code, with its ticket: the code
    /// goes back to it with that ticket, and it takes it only for the ask it has out.
    Vaults(Ticket),
}

/// What an area asks.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Ask for the device check that gates a reveal.
    Reveal(Gate),
    /// Ask the camera for a scan for this purpose.
    Scan(ScanFor),
}

/// The reveal and the scan in flight. A lock and a page left wipe both.
#[derive(Default, AtLock)]
pub(crate) struct Waiting {
    #[lock(session)]
    reveal: Option<Area>,
    #[lock(session)]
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

    /// Whether the scan in flight is Home's.
    pub(crate) fn home_scans(&self) -> bool {
        self.scan == Some(Area::Home)
    }

    /// Whether the scan in flight is Restore a GPG key's Scan the public key.
    pub(crate) fn public_key_scan(&self) -> bool {
        self.scan == Some(Area::GpgPublic)
    }

    /// Whether the scan in flight is the keys area's.
    pub(crate) fn keys_scan(&self) -> bool {
        self.scan == Some(Area::Keys)
    }

    /// The wallet whose key scanner is in flight.
    pub(crate) fn wallet_key(&self) -> Option<WalletId> {
        match self.scan {
            Some(Area::WalletKey(wallet)) => Some(wallet),
            _ => None,
        }
    }

    /// Whether the scan in flight is the wallets area's.
    pub(crate) fn wallets_scan(&self) -> bool {
        self.scan == Some(Area::Wallets)
    }

    /// The area whose reveal waits no more, once.
    pub(crate) fn dropped(&mut self) -> Option<Area> {
        self.reveal.take()
    }

    /// A page other than Add a key's was left. The scan stays where it is Add a key's own
    /// (`kept`): its page has just opened with that scan on (`faraday-keys-area`'s
    /// `left_but_entry`).
    pub(crate) fn left_but_entry(&mut self, kept: bool) {
        self.reveal = None;
        if !(kept && self.keys_scan()) {
            self.scan = None;
        }
    }

    pub(crate) fn left(&mut self) {
        self.reveal = None;
        self.scan = None;
    }
}

// An area's name holds no secret; the `Option` that holds it drops it at a lock.
plain_at_lock!(Area);
