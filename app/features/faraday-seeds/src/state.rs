use faraday_kernel::{AtLock, Public};
use faraday_text::Text;

use crate::read::Read;
use crate::sweep::Sweep;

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

/// The seed passphrase sheet, the Sweep sheet and the Krux timing.
#[derive(AtLock)]
pub struct State {
    /// The seed passphrase sheet: the words waiting, the passphrase pair, a carried passphrase.
    #[lock(typed)]
    read: Read,
    /// The Sweep sheet: the WIF typed, the key read, the review and the signed result.
    #[lock(typed)]
    sweep: Sweep,
    #[lock(public)]
    timing: Timing,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            read: Read::default(),
            sweep: Sweep::default(),
            timing: Timing::default(),
        }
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
}
