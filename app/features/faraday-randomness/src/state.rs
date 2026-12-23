use faraday_kernel::{AtLock, Holds, Public, Waiting, Wiped, plain_at_lock};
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
}

/// Where the camera's stream is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stream {
    Off,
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
    /// The answer to the last `camera::On`: one to an ask before it is late.
    #[lock(session)]
    pub(crate) asking: Waiting,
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
            asking: Waiting::default(),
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

    /// Whether the camera runs or was asked to.
    pub(crate) fn camera_on(&self) -> bool {
        self.asking.live() || self.stream != Stream::Off
    }

    /// Whether typing goes to the roller's number of rolls: the one part of the entry whose keys
    /// come by the page, the rolls' box having its own route.
    #[must_use]
    pub fn count_typed(&self) -> bool {
        self.focus == Some(Part::Rolls)
    }

    /// The dice entry and the part of it the keys go to, for the composite that hosts it: its
    /// blocks are `dice_entry_blocks`.
    pub fn entry(&self) -> (&DiceEntry, Option<Part>) {
        (&self.dice, self.focus)
    }

    /// Whether the one-die roller is offered now: the product offers it, in Practice, with keys
    /// allowed to load (`main`'s `roller_offered`; never on the stick, the Pi or the website).
    pub fn roller_offered(&self, view: &faraday_kernel::View<'_>) -> bool {
        self.offers.roller && view.facts.may_load_keys() && view.mode.practice
    }
}

// A lock puts the camera's stream off: the host's answer of it is not kept.
faraday_kernel::reset_at_lock!(Stream => Stream::Off);

plain_at_lock!(Part);
