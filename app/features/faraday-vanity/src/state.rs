use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::vanity::{self, Kind};
use faraday_kernel::{AtLock, Flow, Holds, Waiting};
use faraday_port::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Rules, State as Field};

use crate::{Dial, Refusal as Why, Step};

/// The longest prefix a person types: a whole Taproot address on a test network.
pub(crate) const MAX_PREFIX: usize = vanity::MAX_ADDRESS_CHARS;
/// Candidates one time notice tests on the account dial: a fixed share of about 100 ms on the
/// device, not worked out from the gap between notices (which is the runtime's wall second and
/// counts the idle wait).
pub(crate) const ACCOUNT_SHARE: u64 = 32;
/// Candidates one time notice tests for a silent payment code (two derivations each).
pub(crate) const SILENT_SHARE: u64 = 16;
/// Candidates one time notice tests on the passphrase dial: one PBKDF2 is about a share.
pub(crate) const PASSPHRASE_SHARE: u64 = 1;

/// What a search found: the address is public; the suffix is part of a passphrase.
pub(crate) struct Found {
    pub(crate) counter: u64,
    pub(crate) account: u32,
    pub(crate) address: Text,
    pub(crate) suffix: SecretText,
}

/// Whether the key `fp` waits for its backup.
pub(crate) fn held(v: &faraday_kernel::View<'_>, fp: Option<Fingerprint>) -> bool {
    use faraday_kernel::session::WaitingItem;
    let Some(fp) = fp else { return false };
    v.session.waiting().iter().any(|w| match w {
        WaitingItem::Held(id) => v.session.key(*id).is_some_and(|k| k.fingerprint == fp),
        WaitingItem::Psbt(_) => false,
    })
}

/// The flow's own state.
pub struct Vanity {
    pub(crate) at: Step,
    pub(crate) key: Option<Fingerprint>,
    pub(crate) dial: Dial,
    /// The kind of address, by its place in `Kind::ALL`.
    pub(crate) script: u8,
    /// The characters typed, the kind's fixed part first: the text-field part's field.
    pub(crate) field: Field,
    pub(crate) cursor: u64,
    pub(crate) tested: u64,
    pub(crate) elapsed_ms: u64,
    pub(crate) last_ms: u64,
    pub(crate) exhausted: bool,
    pub(crate) running: bool,
    pub(crate) found: Option<Found>,
    /// The find's key waits for its backup, as the session said at the find and at each time notice.
    pub(crate) held: bool,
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
            field: Field::new(Rules::any().capped(MAX_PREFIX)),
            cursor: 0,
            tested: 0,
            elapsed_ms: 0,
            last_ms: 0,
            exhausted: false,
            running: false,
            found: None,
            held: false,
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

    /// The characters typed so far, the kind's fixed part included.
    pub(crate) fn prefix(&self) -> &str {
        self.field.secret().as_str()
    }

    /// The characters every address of the kind begins with, which the field starts at.
    pub(crate) fn fixed(&self, net: Network) -> &'static str {
        vanity::fixed_prefix(self.kind(), net)
    }

    /// Whether anything is asked for beyond the fixed part.
    pub(crate) fn has_free(&self, net: Network) -> bool {
        self.prefix().len() > self.fixed(net).len()
    }

    /// Whether `text` can be the prefix: the kind's fixed part and then characters an address of
    /// the kind can have.
    pub(crate) fn accepts(&self, text: &str, net: Network) -> bool {
        text.is_ascii()
            && text.len() <= MAX_PREFIX
            && text.starts_with(self.fixed(net))
            && vanity::can_begin(text, self.kind(), net)
    }

    /// Candidates one time notice tests: a fixed share, whatever the clock says.
    pub(crate) fn share(&self) -> u64 {
        match (self.dial, self.kind()) {
            (Dial::Passphrase, _) => PASSPHRASE_SHARE,
            (Dial::Account, Kind::Silent) => SILENT_SHARE,
            (Dial::Account, Kind::Script(_)) => ACCOUNT_SHARE,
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
        self.exhausted = false;
        self.found = None;
        self.held = false;
        self.running = true;
        self.shown = false;
    }

    /// Takes what one notice's work did; a notice that tested nothing found every counter tried.
    pub(crate) fn ticked(&mut self, tested: u64, now_ms: u64) {
        let span = now_ms.saturating_sub(self.last_ms);
        self.last_ms = now_ms;
        self.tested += tested;
        self.cursor += tested;
        self.elapsed_ms += span;
        if tested == 0 {
            self.exhausted = true;
        }
    }
}

impl Vanity {
    /// The step open.
    pub fn at_step(&self) -> Step {
        self.at
    }

    /// The characters typed so far, the kind's fixed part included.
    pub fn prefix_text(&self) -> &str {
        self.prefix()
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
