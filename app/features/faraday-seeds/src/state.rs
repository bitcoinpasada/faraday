use faraday_kernel::{AtLock, Public};
use faraday_text::Text;

use crate::read::Read;
use crate::shape::Shape;
use crate::sweep::Sweep;

/// Why the wallet the seeds describe cannot be made yet, in the order `main` checks them.
#[derive(Public, PartialEq)]
pub enum Lacks {
    /// The path typed is no normal derivation.
    Derivation,
    /// A seed taken into the flow is no longer in the session.
    SeedUnloaded,
    /// No seed yet.
    NoSeedYet,
    /// A cosigner's box is empty: its place counted from 1.
    NoAccount(usize),
    /// A cosigner's box holds something that is no account key.
    NotAccount(usize),
    /// A cosigner's key is of the other kind of network: its place, the key's network and the
    /// session's.
    OtherNetwork(
        usize,
        faraday_bip::keys::Network,
        faraday_bip::keys::Network,
    ),
    /// The keys in hand are not as many as the wallet's: in hand, wanted.
    KeysInHand(usize, usize),
    /// A key's text could not be worked out, or the description does not read, in words.
    Keys(Text),
    /// The key store refused.
    Taken(Taken),
}

/// What the key store refused.
#[derive(Public, PartialEq)]
pub enum Taken {
    /// In the store's own words.
    Words(Text),
    /// A stick is attached.
    Stick,
    /// Practice takes only its own keys.
    NotAllowed,
    /// The self-test has not passed yet.
    SelfTest,
    /// Any other refusal.
    Other,
}

/// The Krux read's timed run: whether one is out, and how long a short run took here. Both stay
/// across a lock, since neither is secret.
#[derive(Public, Default)]
pub struct Timing {
    pub(crate) rate: Option<u64>,
    pub(crate) out: bool,
}

impl Timing {
    /// Milliseconds a short timed run of PBKDF2 took here, once known.
    #[must_use]
    pub fn rate(&self) -> Option<u64> {
        self.rate
    }

    /// Whether a timed run is out on the worker.
    #[must_use]
    pub fn out(&self) -> bool {
        self.out
    }

    /// A timed run's answer, also a stopped run's, always clears the flag; a rate is kept only
    /// for a run that finished with a nonzero time.
    pub(crate) fn finish(&mut self, ms: Option<u64>) -> Option<u64> {
        self.out = false;
        let rate = ms.filter(|r| *r > 0)?;
        self.rate = Some(rate);
        Some(rate)
    }
}

/// The seeds piece, the seed passphrase sheet, the Sweep sheet and the Krux timing.
#[derive(AtLock)]
pub struct State {
    /// The wallet's shape and its slots: fingerprints and what was typed for a cosigner.
    #[lock(session)]
    shape: Shape,
    /// The seed passphrase sheet: the words waiting, the passphrase pair, a carried passphrase.
    #[lock(typed)]
    read: Read,
    /// The Sweep sheet: the WIF typed, the key read, the review and the signed result.
    #[lock(typed)]
    sweep: Sweep,
    #[lock(public)]
    timing: Timing,
    /// Why the wallet cannot be made yet.
    #[lock(public)]
    lacks: Option<Lacks>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            shape: Shape::default(),
            read: Read::default(),
            sweep: Sweep::default(),
            timing: Timing::default(),
            lacks: None,
        }
    }

    /// The seeds piece.
    #[must_use]
    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    pub(crate) fn shape_mut(&mut self) -> &mut Shape {
        &mut self.shape
    }

    /// The seed passphrase sheet.
    #[must_use]
    pub fn read(&self) -> &Read {
        &self.read
    }

    pub(crate) fn read_mut(&mut self) -> &mut Read {
        &mut self.read
    }

    /// The Sweep sheet.
    #[must_use]
    pub fn sweep(&self) -> &Sweep {
        &self.sweep
    }

    pub(crate) fn sweep_mut(&mut self) -> &mut Sweep {
        &mut self.sweep
    }

    /// The Krux read's timed run.
    #[must_use]
    pub fn timing(&self) -> &Timing {
        &self.timing
    }

    pub(crate) fn timing_mut(&mut self) -> &mut Timing {
        &mut self.timing
    }

    /// Why the wallet cannot be made yet.
    #[must_use]
    pub fn lacks(&self) -> Option<&Lacks> {
        self.lacks.as_ref()
    }

    pub(crate) fn set_lacks(&mut self, lacks: Option<Lacks>) {
        self.lacks = lacks;
    }
}
