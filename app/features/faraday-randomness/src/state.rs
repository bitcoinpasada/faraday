use faraday_kernel::{AtLock, Holds};
use faraday_port::ask::AskId;

use crate::dice::{DiceEntry, Part};
use crate::own::Own;

/// What the product offers beyond what the facts say: a build choice the composite sets
/// (02 §3.1), not a port fact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
pub struct State {
    pub(crate) offers: Offers,
    pub(crate) page: Own,
    pub(crate) stream: Stream,
    /// A batch was just added from the page and the page shows it, with Done and Another.
    pub(crate) done: bool,
    /// The dice entry a host opened (Create's passphrase), its rolls and the one-die roller.
    pub(crate) dice: DiceEntry,
    /// Where the dice entry's typing goes.
    pub(crate) focus: Option<Part>,
    /// The roller's draw of 32 bytes is asked and not answered.
    pub(crate) drawing: bool,
}

impl State {
    pub fn new(offers: Offers) -> State {
        State {
            offers,
            page: Own::unchosen(),
            stream: Stream::Off,
            done: false,
            dice: DiceEntry::default(),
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

impl AtLock for State {
    fn holds(&self) -> Holds {
        let mut holds = self.page.holds();
        holds.typed |= self.dice.holds();
        holds
    }

    fn hide(&mut self) {
        self.page.hide();
    }

    /// Everything goes and nothing is added: a lock restarts the process.
    fn at_lock(&mut self) {
        self.page.at_lock();
        self.dice.at_lock();
        self.focus = None;
        self.drawing = false;
        self.stream = Stream::Off;
        self.done = false;
    }
}
