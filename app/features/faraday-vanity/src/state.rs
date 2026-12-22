use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::vanity::{self, Kind};
use faraday_kernel::reveal::Reveal;
use faraday_kernel::{AtLock, Flow, Holds, JobKind, Waiting};
use faraday_port::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Rules, State as Field};

use crate::{Dial, Refusal as Why, Step};

/// The longest prefix a person types: a whole Taproot address on a test network.
pub(crate) const MAX_PREFIX: usize = vanity::MAX_ADDRESS_CHARS;
/// What a search found: the address is public; the suffix is part of a passphrase.
pub(crate) struct Found {
    pub(crate) counter: u64,
    pub(crate) account: u32,
    pub(crate) address: Text,
    pub(crate) suffix: SecretText,
}

/// The session's search job, whose running entry carries the counter a slice starts at.
const SEARCH_JOB: JobKind = JobKind("session.search");

/// This search's tries so far: the counter the running slice started at, less where the search began.
pub(crate) fn tries(v: &faraday_kernel::View<'_>, cursor: u64) -> Option<u64> {
    let job = v.running.iter().find(|j| j.kind == SEARCH_JOB)?;
    Some(u64::from(job.done).saturating_sub(cursor))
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
    /// The first counter the next search tries: 0, or just past the last find.
    pub(crate) cursor: u64,
    pub(crate) running: bool,
    /// When the search began, on the frame clock, for its rate.
    pub(crate) began_ms: u64,
    /// This search's tries, as the last time notice read them from the running job.
    pub(crate) tried: u64,
    pub(crate) found: Option<Found>,
    /// The find's key waits for its backup, as the session said at the find and at each time notice.
    pub(crate) held: bool,
    /// The passphrase suffix's reveal: on screen only once the device check answered its own ask.
    pub(crate) reveal: Reveal<()>,
    pub(crate) error: Option<Why>,
    /// The session's answer to a key or wallet added is awaited.
    pub(crate) waiting: Waiting,
    pub(crate) using: bool,
    pub(crate) failed: Option<Why>,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<Vanity>;

impl AtLock for Vanity {
    /// The suffix's ask is dropped with the suffix, so an answer after the stick opens nothing.
    fn stick_arrived(&mut self) {
        self.reveal.stick_arrived();
    }

    fn holds(&self) -> Holds {
        Holds {
            typed: self.found.as_ref().is_some_and(|f| !f.suffix.is_empty()),
            session: self.key.is_some(),
            ..Holds::NONE
        }
    }

    /// The suffix comes off the screen; its ask stays, so the answer after the Devices sheet's
    /// I understand opens it.
    fn hide(&mut self) {
        self.reveal.hide();
    }

    fn at_lock(&mut self) {
        // The find's suffix wipes as it drops; the ticket count and the reveal's count of asks go
        // on, its ask dropped.
        let mut waiting = std::mem::take(&mut self.waiting);
        waiting.at_lock();
        let reveal = self.fresh_reveal();
        *self = Vanity::new();
        self.waiting = waiting;
        self.reveal = reveal;
    }
}

impl Vanity {
    pub(crate) fn new() -> Vanity {
        Vanity {
            at: Step::Key,
            key: None,
            dial: Dial::Account,
            script: 2,
            field: Field::new(Rules::public().capped(MAX_PREFIX)),
            cursor: 0,
            running: false,
            began_ms: 0,
            tried: 0,
            found: None,
            held: false,
            reveal: Reveal::new(0),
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

    /// Starts the run: at zero, or just past the last find. The session's job does the work.
    pub(crate) fn begin(&mut self) {
        self.cursor = self
            .found
            .as_ref()
            .map_or(0, |f| f.counter.saturating_add(1));
        self.found = None;
        self.failed = None;
        self.using = false;
        self.held = false;
        self.running = true;
        self.tried = 0;
        self.reveal.forget();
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
        self.found.is_some() && self.reveal.is_open(())
    }

    /// The suffix, lent to the drawing only while it shows.
    pub(crate) fn suffix(&self) -> Option<&str> {
        match &self.found {
            Some(f) if self.suffix_shown() => Some(f.suffix.as_str()),
            _ => None,
        }
    }

    /// The reveal taken out for a fresh state: its ask dropped and its count of asks kept, so a
    /// late answer to an ask made before is never taken for a later one's.
    pub(crate) fn fresh_reveal(&mut self) -> Reveal<()> {
        self.reveal.forget();
        core::mem::replace(&mut self.reveal, Reveal::new(0))
    }

    /// Whether a search is under way.
    pub fn searching(&self) -> bool {
        self.running
    }
}
