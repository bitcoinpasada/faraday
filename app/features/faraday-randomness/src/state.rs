use faraday_kernel::{AtLock, Holds};
use faraday_port::ask::AskId;

use crate::own::Own;

/// What the product offers beyond what the facts say: a build choice the composite sets
/// (02 §3.1), not a port fact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
}

impl State {
    pub fn new(offers: Offers) -> State {
        State {
            offers,
            page: Own::unchosen(),
            stream: Stream::Off,
            done: false,
        }
    }
}

impl AtLock for State {
    fn holds(&self) -> Holds {
        self.page.holds()
    }

    fn hide(&mut self) {
        self.page.hide();
    }

    /// Everything goes and nothing is added: a lock restarts the process.
    fn at_lock(&mut self) {
        self.page.at_lock();
        self.stream = Stream::Off;
        self.done = false;
    }
}
