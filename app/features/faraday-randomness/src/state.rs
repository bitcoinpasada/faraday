use faraday_kernel::{AtLock, Holds, Public, Wiped, plain_at_lock};
use faraday_port::ask::AskId;

use crate::dice::{DiceEntry, Part};
use crate::own::Own;

/// What the product offers beyond what the facts say: a build choice the composite sets
/// (02 §3.1), not a port fact.
#[derive(Public, Copy, Default, PartialEq, Eq)]
pub struct Offers {
    /// A pointer and keys are offered as a source.
    pub pointer_keys: bool,
    /// The one-die roller is offered (Faraday Demo's Practice).
    pub roller: bool,
    /// The host does not route the camera's frames to the feature, so Camera is not offered as
    /// a source and is refused.
    pub no_camera: bool,
}

/// Where the camera's stream is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stream {
    Off,
    /// `camera::On` is asked and not answered.
    Starting,
    /// The stream the `Started` answer named.
    On(AskId),
}

/// What Add randomness holds: the batch being entered, wiped as it is added, as the page goes
/// and at the lock; the counts of what was added are the session's (03 §7).
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    pub(crate) offers: Offers,
    #[lock(typed)]
    pub(crate) page: Own,
    #[lock(session)]
    pub(crate) stream: Stream,
    /// A batch was just added from the page and the page shows it, with Done and Another.
    #[lock(session)]
    pub(crate) done: bool,
    /// The dice entry a host opened (Create's passphrase), its rolls and the one-die roller.
    #[lock(typed)]
    pub(crate) dice: Wiped<DiceEntry>,
    /// Where the dice entry's typing goes.
    #[lock(session)]
    pub(crate) focus: Option<Part>,
    /// The roller's draw of 32 bytes is asked and not answered.
    #[lock(session)]
    pub(crate) drawing: bool,
}

impl State {
    /// A fresh state with the given sources offered.
    pub fn new(offers: Offers) -> State {
        State {
            offers,
            page: Own::unchosen(),
            stream: Stream::Off,
            done: false,
            dice: Wiped::new(
                DiceEntry::default(),
                |d| Holds::secret(d.holds()),
                DiceEntry::at_lock,
            ),
            focus: None,
            drawing: false,
        }
    }

    /// Whether the one-die roller is offered now: the product offers it, in Practice, with keys
    /// allowed to load (`main`'s `roller_offered`; never on the stick, the Pi or the website).
    pub fn roller_offered(&self, view: &faraday_kernel::View<'_>) -> bool {
        self.offers.roller && view.facts.may_load_keys() && view.mode.practice
    }
}

/// A lock puts the camera's stream off: the host's answer of it is not kept.
impl AtLock for Stream {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Stream::Off;
    }
}

plain_at_lock!(Part);
