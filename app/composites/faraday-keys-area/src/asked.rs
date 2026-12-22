//! What a child asked of the device that waits for an answer: which child, so the answer goes to
//! it and to no other (03 A7: the composite reads nothing in a child's state).

use faraday_kernel::{AtLock, Gate, Public, ScanFor, plain_at_lock};

/// A child that can ask for a reveal or a scan.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Asker {
    /// The key gen feature, as the one that asked.
    KeyGen,
    /// The add key feature, as the one that asked.
    AddKey,
    /// The krux feature, as the one that asked.
    Krux,
    /// The sheet that opens a Krux code over any page, as the one that asked.
    KruxSheet,
    /// The bip85 feature, as the one that asked.
    Bip85,
    /// The convert feature, as the one that asked.
    Convert,
    /// The vanity feature, as the one that asked.
    Vanity,
    /// The secure boot feature, as the one that asked.
    SecureBoot,
    /// The codex32 worksheet, as the one that asked (its Eye).
    CodexShares,
}

/// The page a Krux code is opened for, over which its sheet comes: what the code held goes back to
/// it, as a SeedQR read there does (`docs/KEF.md` §6).
#[derive(Public, Copy, PartialEq, Eq, Default)]
pub enum KruxFor {
    /// No page that takes a seed itself: the seed sheet asks how it loads.
    #[default]
    SeedSheet,
    /// The Seed card of My seed makes my wallet or Check a multisig setup.
    SeedCard,
    /// What do you have?, of Spend from a backup.
    Intake,
    /// This key slot (from 0) of Make a new wallet.
    Slot(u8),
    /// Add a key's own Scan, with what Add a key was begun for kept.
    AddKey,
    /// The key scanner of this wallet, opened by a spend short of a key.
    Wallet(faraday_kernel::WalletId),
}

/// A child's ask, on its way up with the child that made it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Ask {
    /// A reveal asked by a feature.
    Reveal(Asker, Gate),
    /// A scan asked by a feature.
    Scan(Asker, ScanFor),
}

/// A reveal ask in flight: the child and the gate it waits on.
#[derive(Clone, Copy)]
struct Pending {
    who: Asker,
    gate: Gate,
}

/// The reveal and the scan in flight. A lock and leaving Add a key's page wipe both; leaving any
/// other page of the area keeps Add a key's own and wipes the rest. An answer to an ask wiped is
/// dropped.
#[derive(Default, AtLock)]
pub(crate) struct Asked {
    #[lock(session)]
    reveal: Option<Pending>,
    #[lock(session)]
    scan: Option<Asker>,
}

impl Asked {
    /// Remember a reveal ask. One slot, as `main` had: the newest ask replaces the open one, so
    /// the older gate's answer clears nothing.
    pub(crate) fn ask_reveal(&mut self, who: Asker, gate: Gate) {
        self.reveal = Some(Pending { who, gate });
    }

    /// Remember a scan ask, on the same terms.
    pub(crate) fn ask_scan(&mut self, who: Asker) {
        self.scan = Some(who);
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

    /// Whether the scan in flight is Add a key's own, New key's Scan a SeedQR for a slot included.
    pub(crate) fn key_scans(&self) -> bool {
        self.scan == Some(Asker::AddKey)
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

    /// A page other than Add a key's was left: nothing waits but Add a key's own asks, made on
    /// its page (New key's Scan a SeedQR for a slot opens that page and scans there).
    pub(crate) fn left_but_entry(&mut self) {
        self.reveal = self.reveal.filter(|p| p.who == Asker::AddKey);
        self.scan = self.scan.filter(|who| *who == Asker::AddKey);
    }
}

// A child's name and a gate hold no secret; the `Option` that holds them drops them at a lock.
plain_at_lock!(KruxFor, Asker, Pending);
