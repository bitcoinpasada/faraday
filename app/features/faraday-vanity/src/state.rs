use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::vanity::{self, Kind};
use faraday_kernel::{AtLock, Flow, Holds, Waiting};
use faraday_port::Text;
use faraday_text::secret::SecretText;

use crate::{Dial, Refusal as Why, Step};

/// The longest prefix a person types: a whole Taproot address on a test network.
pub(crate) const MAX_PREFIX: usize = vanity::MAX_ADDRESS_CHARS;
/// How long one tick aims to spend grinding, in milliseconds.
pub(crate) const TICK_MS: u64 = 100;
/// The first budget of each search.
pub(crate) const FIRST_BUDGET: u64 = 8;
/// The largest budget one tick takes.
pub(crate) const MAX_BUDGET: u64 = 8192;

/// What a search found: the address is public; the suffix is part of a passphrase.
pub(crate) struct Found {
    pub(crate) counter: u64,
    pub(crate) account: u32,
    pub(crate) address: Text,
    pub(crate) suffix: SecretText,
}

/// The flow's own state.
pub struct Vanity {
    pub(crate) at: Step,
    pub(crate) key: Option<Fingerprint>,
    pub(crate) dial: Dial,
    /// The kind of address, by its place in `Kind::ALL`.
    pub(crate) script: u8,
    pub(crate) prefix: Text,
    pub(crate) cursor: u64,
    pub(crate) tested: u64,
    pub(crate) elapsed_ms: u64,
    pub(crate) last_ms: u64,
    pub(crate) budget: u64,
    pub(crate) exhausted: bool,
    pub(crate) running: bool,
    pub(crate) found: Option<Found>,
    /// The passphrase suffix is on screen.
    pub(crate) shown: bool,
    /// The device check was asked whether the suffix may show.
    pub(crate) revealing: bool,
    pub(crate) error: Option<Why>,
    /// The session's answer to a key or wallet added is awaited.
    pub(crate) waiting: Waiting,
    pub(crate) using: bool,
    pub(crate) failed: Option<Why>,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Vanity>;

impl AtLock for Vanity {
    fn holds(&self) -> Holds {
        Holds {
            typed: self.found.as_ref().is_some_and(|f| !f.suffix.is_empty()),
            session: self.key.is_some(),
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {
        self.shown = false;
        self.revealing = false;
    }

    fn at_lock(&mut self) {
        // The find's suffix wipes as it drops; the ticket count goes on.
        let mut waiting = std::mem::take(&mut self.waiting);
        waiting.at_lock();
        *self = Vanity::new();
        self.waiting = waiting;
    }
}

impl Vanity {
    pub(crate) fn new() -> Vanity {
        Vanity {
            at: Step::Key,
            key: None,
            dial: Dial::Account,
            script: 2,
            prefix: Text::new(),
            cursor: 0,
            tested: 0,
            elapsed_ms: 0,
            last_ms: 0,
            budget: FIRST_BUDGET,
            exhausted: false,
            running: false,
            found: None,
            shown: false,
            revealing: false,
            error: None,
            waiting: Waiting::default(),
            using: false,
            failed: None,
        }
    }

    pub(crate) fn kind(&self) -> Kind {
        Kind::ALL
            .get(usize::from(self.script))
            .copied()
            .unwrap_or(Kind::ALL[2])
    }

    /// The characters every address of the kind begins with, which the field starts at.
    pub(crate) fn fixed_len(&self, net: Network) -> usize {
        vanity::fixed_prefix(self.kind(), net).len()
    }

    /// Whether anything is asked for beyond the fixed part.
    pub(crate) fn has_free(&self, net: Network) -> bool {
        self.prefix.len() > self.fixed_len(net)
    }

    /// The prefix reset to the kind's fixed characters.
    pub(crate) fn reset_prefix(&mut self, net: Network) {
        self.prefix = Text::of(vanity::fixed_prefix(self.kind(), net));
    }

    /// Adds `c` where it can continue an address of this kind.
    pub(crate) fn push(&mut self, c: char, net: Network) -> bool {
        if !c.is_ascii() || self.prefix.len() >= MAX_PREFIX {
            return false;
        }
        let mut next = Text::of(self.prefix.as_str());
        next.push(c);
        if !vanity::can_begin(next.as_str(), self.kind(), net) {
            return false;
        }
        self.prefix = next;
        true
    }

    /// Deletes the last character, down to the fixed part.
    pub(crate) fn pop(&mut self, net: Network) {
        if self.prefix.len() > self.fixed_len(net) {
            self.prefix.pop();
        }
    }

    /// Candidates a second, measured over the ticks so far.
    pub(crate) fn per_second(&self) -> Option<f64> {
        (self.elapsed_ms > 0 && self.tested > 0)
            .then(|| self.tested as f64 * 1000.0 / self.elapsed_ms as f64)
    }

    /// Starts the run: at zero, or just past the last find.
    pub(crate) fn begin(&mut self, now_ms: u64) {
        self.cursor = self
            .found
            .as_ref()
            .map_or(0, |f| f.counter.saturating_add(1));
        self.tested = 0;
        self.elapsed_ms = 0;
        self.last_ms = now_ms;
        self.budget = FIRST_BUDGET;
        self.exhausted = false;
        self.found = None;
        self.running = true;
        self.shown = false;
    }

    /// Takes what one tick did and resizes the next budget to about `TICK_MS`.
    pub(crate) fn ticked(&mut self, tested: u64, now_ms: u64) {
        let span = now_ms.saturating_sub(self.last_ms).max(1);
        self.last_ms = now_ms;
        self.tested += tested;
        self.cursor += tested;
        self.elapsed_ms += span;
        if tested == 0 {
            self.exhausted = true;
            return;
        }
        let next = (u128::from(tested) * u128::from(TICK_MS) / u128::from(span)).max(1);
        self.budget = u64::try_from(next)
            .unwrap_or(MAX_BUDGET)
            .clamp(1, MAX_BUDGET);
    }
}

impl Vanity {
    /// The step open.
    pub fn at_step(&self) -> Step {
        self.at
    }

    /// The characters typed so far, the kind's fixed part included.
    pub fn prefix_text(&self) -> &str {
        self.prefix.as_str()
    }

    /// The address a search found.
    pub fn found_address(&self) -> Option<&str> {
        self.found.as_ref().map(|f| f.address.as_str())
    }

    /// Whether the passphrase suffix of a find is held.
    pub fn suffix_held(&self) -> bool {
        self.found.as_ref().is_some_and(|f| !f.suffix.is_empty())
    }

    /// Whether the suffix is on screen.
    pub fn suffix_shown(&self) -> bool {
        self.shown
    }

    /// Whether a search is under way.
    pub fn searching(&self) -> bool {
        self.running
    }
}
